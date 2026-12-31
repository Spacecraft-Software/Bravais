// SPDX-License-Identifier: GPL-3.0-or-later
//
// Output plumbing for the Spacecraft Software CLI Standard: the `metadata` +
// `data` envelope, the structured error object, the severity ladder, and the
// mode-detection cascade that decides between them. Same shape as
// pkgs/steelbore-touchpad-toggle/src/output.rs, plus `yaml` and `csv`.
//
// Rust guideline compliant 2026-05-18

use std::io::{IsTerminal, Write};

use serde::Serialize;
use serde_json::Value;

use crate::theme::{Active, Inputs, Role};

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

/// Canonical exit codes (CLI Standard §4). `steelbore-brightness schema`
/// publishes this table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Exit {
    Success = 0,
    Failure = 1,
    Usage = 2,
    NotFound = 3,
    Permission = 4,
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
    /// The full-screen slider
    Explore,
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

    /// The theme role that colors the tag.
    const fn role(self) -> Role {
        match self {
            Self::Info => Role::Structure,
            Self::Ok => Role::Success,
            Self::Warn => Role::Warning,
            Self::Error => Role::Error,
        }
    }
}

/// The SGR sequence for a severity tag under the machine's theme.
fn tint(level: Level) -> String {
    Active::resolve(&Inputs::from_env(None, false)).sgr(level.role())
}

/// Resolved output policy for one run.
#[derive(Debug, Clone, Copy)]
pub struct Out {
    pub format: Format,
    pub color: bool,
    /// Severity floor: messages below this are dropped.
    pub floor: Level,
}

impl Out {
    /// The CLI Standard §5 detection cascade, first match wins. The agent
    /// check is PRESENCE-based: a live harness exports a descriptive string
    /// (`AI_AGENT=claude-code_…`), never just `1`.
    pub fn resolve(format: Option<Format>, color: ColorWhen, verbose: bool, quiet: bool) -> Self {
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
        }
    }

    /// Emit a diagnostic. Always stderr: stdout is data only.
    pub fn say(self, level: Level, msg: &str) {
        if level < self.floor {
            return;
        }
        let mut err = std::io::stderr().lock();
        if self.format == Format::Human {
            if self.color {
                let _ = writeln!(err, "{}{}\x1b[0m {msg}", tint(level), level.tag());
            } else {
                let _ = writeln!(err, "{} {msg}", level.tag());
            }
        } else {
            let obj = serde_json::json!({
                "diagnostic": {
                    "level": level.name(),
                    "message": msg,
                    "timestamp": now_utc(),
                }
            });
            let _ = writeln!(err, "{obj}");
        }
    }

    /// Emit a single-record payload on stdout. `jsonl` and `csv` carry the
    /// record without the envelope.
    pub fn emit<T: Serialize>(self, command: &str, data: &T, human: &str) {
        let mut sink = std::io::stdout().lock();
        let line = match self.format {
            Format::Human => {
                let _ = write!(sink, "{human}");
                return;
            }
            Format::Json | Format::Explore => serde_json::to_string(&Response::new(command, data)),
            Format::Jsonl => serde_json::to_string(data),
            Format::Yaml => serde_json::to_value(Response::new(command, data)).map(|v| yaml(&v, 0)),
            Format::Csv => serde_json::to_value(data).map(|v| csv(&v)),
        };
        match line {
            Ok(s) => {
                let _ = writeln!(sink, "{}", s.trim_end_matches('\n'));
            }
            Err(e) => self.say(Level::Error, &format!("cannot serialize output: {e}")),
        }
    }

    /// Emit a structured error and return its exit code.
    pub fn fail(self, err: &AppError) -> i32 {
        let mut sink = std::io::stderr().lock();
        if self.format == Format::Human {
            let tag = Level::Error.tag();
            if self.color {
                let _ = writeln!(sink, "{}{tag}\x1b[0m {}", tint(Level::Error), err.message);
            } else {
                let _ = writeln!(sink, "{tag} {}", err.message);
            }
            let _ = writeln!(sink, "        try: {}", err.hint);
        } else {
            let obj = serde_json::json!({ "error": err });
            let _ = writeln!(sink, "{obj}");
        }
        err.exit_code
    }
}

/// Block-style YAML. Scalars are written as JSON, which YAML reads as is.
fn yaml(value: &Value, indent: usize) -> String {
    let pad = " ".repeat(indent);
    let entry = |head: String, v: &Value| match v {
        Value::Object(m) if !m.is_empty() => format!("{pad}{head}\n{}", yaml(v, indent + 2)),
        Value::Array(a) if !a.is_empty() => format!("{pad}{head}\n{}", yaml(v, indent + 2)),
        other => format!("{pad}{head} {other}\n"),
    };
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(k, v)| entry(format!("{}:", Value::from(k.as_str())), v))
            .collect(),
        Value::Array(items) => items.iter().map(|v| entry("-".to_owned(), v)).collect(),
        other => format!("{pad}{other}\n"),
    }
}

/// A header line and one row for a flat record; nested values stay JSON.
fn csv(value: &Value) -> String {
    let quote = |s: String| {
        if s.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s
        }
    };
    let Value::Object(map) = value else {
        return quote(value.to_string());
    };
    let head: Vec<String> = map.keys().map(|k| quote(k.clone())).collect();
    let row: Vec<String> = map
        .values()
        .map(|v| {
            quote(match v {
                Value::String(t) => t.clone(),
                other => other.to_string(),
            })
        })
        .collect();
    format!("{}\n{}\n", head.join(","), row.join(","))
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
    fn yaml_and_csv_render_a_record() {
        let v = serde_json::json!({"device": "a,b", "percent": 40});
        assert_eq!(yaml(&v, 0), "\"device\": \"a,b\"\n\"percent\": 40\n");
        assert_eq!(csv(&v), "device,percent\n\"a,b\",40\n");
    }

    #[test]
    fn timestamps_are_utc_with_z() {
        assert!(now_utc().ends_with('Z'));
    }
}
