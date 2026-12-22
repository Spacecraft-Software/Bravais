// SPDX-License-Identifier: GPL-3.0-or-later
//
// Output plumbing for the Spacecraft Software CLI Standard: the `metadata` +
// `data` envelope, the structured error object, the severity ladder, and the
// mode-detection cascade that decides between them. Same shape as
// pkgs/preflight/src/output.rs; shaped.rs renders the `yaml` and `csv` forms.

use std::io::{IsTerminal, Write};

use serde::Serialize;
use serde_json::Value;

use crate::shaped;

/// Wire format for a successful command (CLI Standard §6).
#[derive(Debug, Serialize)]
pub struct Response<T: Serialize> {
    pub metadata: Metadata,
    pub data: T,
}

#[derive(Debug, Serialize)]
pub struct Metadata {
    pub tool: &'static str,
    pub version: &'static str,
    pub command: String,
    /// ISO 8601 UTC with the mandatory `Z` suffix (Standard §14.2).
    pub timestamp: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_agent: Option<String>,
    pub maintainer: &'static str,
    pub website: &'static str,
}

pub const MAINTAINER: &str = "Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";
/// The project URL: lib/identity.nix `urls.home`, injected by build.rs.
pub const WEBSITE: &str = env!("STEELBORE_OS_URL");

impl<T: Serialize> Response<T> {
    pub fn new(command: &str, data: T) -> Self {
        Self {
            metadata: Metadata {
                tool: env!("CARGO_PKG_NAME"),
                version: env!("CARGO_PKG_VERSION"),
                command: command.to_owned(),
                timestamp: now_utc(),
                tool_agent: detect_tool_agent(),
                maintainer: MAINTAINER,
                website: WEBSITE,
            },
            data,
        }
    }
}

/// ISO 8601 UTC, second precision, `Z`-suffixed.
pub fn now_utc() -> String {
    jiff::Timestamp::now()
        .round(jiff::Unit::Second)
        .unwrap_or_else(|_| jiff::Timestamp::now())
        .to_string()
}

/// Which harness is driving us, if any. Reported, never used to gate behavior.
fn detect_tool_agent() -> Option<String> {
    for var in ["CLAUDECODE", "CURSOR_AGENT", "GEMINI_CLI"] {
        if std::env::var_os(var).is_some() {
            return Some(var.to_ascii_lowercase().replace('_', "-"));
        }
    }
    None
}

/// Canonical exit codes (CLI Standard §4). `steelbore-menu schema`
/// publishes this table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Exit {
    Failure = 1,
    Usage = 2,
    NotFound = 3,
    Permission = 4,
    /// The record file is damaged.
    Conflict = 5,
}

/// Structured error object (CLI Standard §8). `hint` carries a command the
/// caller can run verbatim.
#[derive(Debug, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub exit_code: i32,
    pub message: String,
    pub hint: String,
    pub timestamp: String,
    pub command: String,
    pub docs_url: &'static str,
}

impl AppError {
    pub fn new(
        code: &'static str,
        exit: Exit,
        message: impl Into<String>,
        hint: impl Into<String>,
        command: &str,
    ) -> Self {
        Self {
            code,
            exit_code: exit as i32,
            message: message.into(),
            hint: hint.into(),
            timestamp: now_utc(),
            command: command.to_owned(),
            docs_url: WEBSITE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Format {
    Human,
    Json,
    Jsonl,
    Yaml,
    Csv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ColorWhen {
    Auto,
    Always,
    Never,
}

/// Severity ladder. Color is never the sole carrier of meaning (Standard
/// §18.2.1), so every line also carries its bracketed tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Info = 0,
    Ok = 1,
    Warn = 2,
    Error = 3,
}

impl Level {
    const fn tag(self) -> &'static str {
        match self {
            Self::Info => "[INFO]",
            Self::Ok => "[OK]",
            Self::Warn => "[WARN]",
            Self::Error => "[ERROR]",
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    /// Steelbore Modern role tokens, as the nearest 256-color ANSI index:
    /// info -> structure, ok -> success, warn -> warning, error -> error.
    const fn ansi(self) -> &'static str {
        match self {
            Self::Info => "\x1b[38;5;141m",
            Self::Ok => "\x1b[38;5;154m",
            Self::Warn => "\x1b[38;5;207m",
            Self::Error => "\x1b[38;5;203m",
        }
    }
}

/// Resolved output policy for one run.
#[derive(Debug, Clone, Copy)]
pub struct Out {
    pub format: Format,
    pub color: bool,
    /// Severity floor: messages below this are dropped.
    pub floor: Level,
    /// End records with NUL instead of a newline (`--print0`).
    pub print0: bool,
}

impl Out {
    /// The CLI Standard §5 detection cascade, first match wins. The agent
    /// check is PRESENCE-based: a live harness exports a descriptive string
    /// (`AI_AGENT=claude-code_…`), never just `1`.
    pub fn resolve(
        format: Option<Format>,
        color: ColorWhen,
        verbose: bool,
        quiet: bool,
        print0: bool,
    ) -> Self {
        let agent = is_agent_env();
        let tty = std::io::stdout().is_terminal();

        let format = format.unwrap_or(if agent || !tty {
            Format::Json
        } else {
            Format::Human
        });

        let color = match color {
            ColorWhen::Never => false,
            ColorWhen::Always => true,
            ColorWhen::Auto => {
                format == Format::Human
                    && std::io::stderr().is_terminal()
                    && !agent
                    && std::env::var_os("NO_COLOR").is_none()
                    && std::env::var("TERM").as_deref() != Ok("dumb")
            }
        };

        // Agent mode raises the floor to warn; explicit flags beat detection.
        let floor = if quiet {
            Level::Error
        } else if verbose {
            Level::Info
        } else if agent {
            Level::Warn
        } else {
            Level::Ok
        };

        Self {
            format,
            color,
            floor,
            print0,
        }
    }

    /// Emit a diagnostic. Always stderr: stdout is data only. `hint` is a
    /// command that can be run as it is.
    pub fn say(self, level: Level, code: &str, msg: &str, hint: Option<&str>) {
        if level < self.floor {
            return;
        }
        let mut err = std::io::stderr().lock();
        if self.format == Format::Human {
            if self.color {
                let _ = writeln!(err, "{}{}\x1b[0m {msg}", level.ansi(), level.tag());
            } else {
                let _ = writeln!(err, "{} {msg}", level.tag());
            }
            if let Some(h) = hint {
                let _ = writeln!(err, "  hint: {h}");
            }
        } else {
            let mut diagnostic = serde_json::json!({
                "severity": level.name(),
                "code": code,
                "message": msg,
                "timestamp": now_utc(),
                "command": std::env::args().collect::<Vec<_>>().join(" "),
            });
            if let Some(h) = hint {
                diagnostic["hint"] = Value::from(h);
            }
            let _ = writeln!(err, "{}", serde_json::json!({ "diagnostic": diagnostic }));
        }
    }

    /// Emit the payload on stdout.
    pub fn emit(self, command: &str, data: &Value, human: &str) {
        let end = if self.print0 { '\0' } else { '\n' };
        let envelope = Response::new(command, data);
        let text = match self.format {
            Format::Human if self.print0 => human.replace('\n', "\0"),
            Format::Human => human.to_owned(),
            Format::Json => {
                serde_json::to_string(&envelope).map_or_else(|_| String::new(), |s| s + "\n")
            }
            Format::Jsonl => shaped::records(data)
                .iter()
                .flat_map(|r| [r.to_string(), end.to_string()])
                .collect(),
            Format::Yaml => shaped::yaml(&serde_json::to_value(&envelope).unwrap_or_default()),
            Format::Csv => shaped::csv(&shaped::records(data)),
        };
        // A closed pipe (`| head`) is not an error worth reporting.
        let _ = write!(std::io::stdout().lock(), "{text}");
    }

    /// Emit a structured error and return its exit code.
    pub fn fail(self, err: &AppError) -> i32 {
        let mut sink = std::io::stderr().lock();
        if self.format == Format::Human {
            let tag = Level::Error.tag();
            if self.color {
                let _ = writeln!(sink, "{}{tag}\x1b[0m {}", Level::Error.ansi(), err.message);
            } else {
                let _ = writeln!(sink, "{tag} {}", err.message);
            }
            let _ = writeln!(sink, "  hint: {}", err.hint);
        } else {
            let obj = serde_json::json!({ "error": err });
            let _ = writeln!(sink, "{obj}");
        }
        err.exit_code
    }
}

pub fn is_agent_env() -> bool {
    for v in ["AI_AGENT", "AGENT"] {
        if std::env::var_os(v).is_some_and(|val| !val.is_empty()) {
            return true;
        }
    }
    matches!(std::env::var("CI").as_deref(), Ok(v) if !v.is_empty() && v != "0" && v != "false")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_utc_with_z() {
        assert!(now_utc().ends_with('Z'));
    }
}
