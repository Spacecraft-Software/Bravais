// SPDX-License-Identifier: GPL-3.0-or-later
//
// Output plumbing for the Spacecraft Software CLI Standard: the `metadata` +
// `data` envelope, the structured error object, the severity ladder and the
// mode-detection cascade. Adapted from pkgs/preflight/src/output.rs so the two
// Bravais tools speak the same wire format.

use std::io::{IsTerminal, Write};

use serde::Serialize;

use crate::theme::Theme;

pub const MAINTAINER: &str = "Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";
/// The project URL: lib/identity.nix `urls.home`, injected by build.rs.
pub const WEBSITE: &str = env!("STEELBORE_OS_URL");

/// Wire format for a successful command (CLI Standard §6).
#[derive(Debug, Serialize)]
pub struct Response<'a, T: Serialize> {
    pub metadata: Metadata,
    pub data: &'a T,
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
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dry_run: bool,
    pub maintainer: &'static str,
    pub website: &'static str,
}

/// ISO 8601 UTC, second precision, `Z`-suffixed.
pub fn now_utc() -> String {
    let now = jiff::Timestamp::now();
    now.round(jiff::Unit::Second).unwrap_or(now).to_string()
}

/// Which harness is driving us, if any. Reported, never used to gate behavior.
fn detect_tool_agent() -> Option<String> {
    ["CLAUDECODE", "CURSOR_AGENT", "GEMINI_CLI"]
        .into_iter()
        .find(|var| std::env::var_os(var).is_some())
        .map(|var| var.to_ascii_lowercase().replace('_', "-"))
}

/// Canonical exit codes (CLI Standard §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Exit {
    Success = 0,
    Failure = 1,
    Usage = 2,
    NotFound = 3,
    /// An image of the same name but different content is already in the
    /// library; Wall-Y never overwrites one.
    Conflict = 5,
}

/// Structured error object (CLI Standard §8). `hint` carries a command the
/// caller can run verbatim to get unstuck.
#[derive(Debug, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub exit_code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    pub timestamp: String,
    pub command: String,
    pub docs_url: &'static str,
}

impl AppError {
    pub fn new(code: &'static str, exit: Exit, message: impl Into<String>, command: &str) -> Self {
        Self {
            code,
            exit_code: exit as i32,
            message: message.into(),
            hint: None,
            timestamp: now_utc(),
            command: command.to_owned(),
            docs_url: WEBSITE,
        }
    }

    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Format {
    Human,
    Json,
    /// One JSON object per line: the records of `list`, or the payload of
    /// any other command.
    Jsonl,
    /// The interactive picker (CLI Standard §5).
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
    pub const fn tag(self) -> &'static str {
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
}

/// Presence-based agent detection (CLI Standard §5). A live Claude Code
/// session exports `AI_AGENT=claude-code_2-1-218_agent`, so comparing against
/// `"1"` would miss the very harness it runs under. `CI` alone carries a
/// truthy/falsy value.
pub fn is_agent_env() -> bool {
    agent_from(|v| std::env::var(v).ok())
}

/// [`is_agent_env`] over an arbitrary lookup, so it is testable without
/// touching the process environment.
pub fn agent_from(get: impl Fn(&str) -> Option<String>) -> bool {
    let set = |v: &str| get(v).is_some_and(|s| !s.is_empty());
    let truthy = |v: &str| get(v).is_some_and(|s| !s.is_empty() && s != "0" && s != "false");
    set("AI_AGENT") || set("AGENT") || truthy("CI")
}

/// Standard §18.1: flag beats `SPACECRAFT_A11Y`, which beats default-off.
pub fn resolve_a11y(flag: Option<bool>) -> bool {
    if let Some(v) = flag {
        return v;
    }
    matches!(
        std::env::var("SPACECRAFT_A11Y")
            .ok()
            .as_deref()
            .map(str::trim),
        Some("1" | "true")
    )
}

/// Resolved output policy for one run.
#[derive(Debug, Clone)]
pub struct Out {
    pub format: Format,
    pub color: bool,
    /// Severity floor: messages below this are dropped.
    pub floor: Level,
    /// An AI agent or CI is driving: never prompt, never open the picker.
    pub agent: bool,
    /// Standard §18 accessible mode: linear output, no redraw.
    pub accessible: bool,
    /// Restrict JSON records to these fields (`--fields`).
    pub fields: Option<Vec<String>>,
    pub theme: Theme,
}

impl Out {
    /// The CLI Standard §5 cascade, first match wins: explicit flag, agent
    /// environment, stdout TTY (human), otherwise JSON.
    pub fn resolve(
        format: Option<Format>,
        color: ColorWhen,
        verbose: bool,
        quiet: bool,
        accessible: bool,
        fields: Option<Vec<String>>,
        theme: Theme,
    ) -> Self {
        let agent = is_agent_env();
        let tty = std::io::stdout().is_terminal();
        let format = match format {
            Some(Format::Explore) | None if agent || !tty => Format::Json,
            Some(Format::Explore) => Format::Explore,
            None => Format::Human,
            Some(f) => f,
        };
        let color = match color {
            ColorWhen::Never => false,
            ColorWhen::Always => true,
            ColorWhen::Auto => {
                matches!(format, Format::Human | Format::Explore)
                    && tty
                    && !agent
                    && std::env::var_os("NO_COLOR").is_none()
                    && std::env::var("TERM").as_deref() != Ok("dumb")
            }
        };
        // Explicit flags beat environment detection; an agent's floor is
        // `warn` so it pays only for failures and degradations.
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
            agent,
            accessible,
            fields,
            theme,
        }
    }

    pub const fn machine(&self) -> bool {
        matches!(self.format, Format::Json | Format::Jsonl)
    }

    /// Emit a diagnostic. Always stderr: stdout is data only (non-negotiable
    /// #7), so a report stays pipeable while narrating.
    pub fn say(&self, level: Level, msg: &str) {
        self.say_hint(level, msg, None);
    }

    pub fn say_hint(&self, level: Level, msg: &str, hint: Option<&str>) {
        if level < self.floor {
            return;
        }
        let mut sink = std::io::stderr().lock();
        if self.machine() {
            let mut obj = serde_json::json!({
                "diagnostic": { "level": level.name(), "message": msg, "timestamp": now_utc() }
            });
            if let Some(h) = hint {
                obj["diagnostic"]["hint"] = serde_json::Value::from(h);
            }
            let _ = writeln!(sink, "{obj}");
            return;
        }
        let tag = self.paint_tag(level);
        let _ = writeln!(sink, "{tag} {msg}");
        if let Some(h) = hint {
            let _ = writeln!(sink, "       try: {h}");
        }
    }

    /// The tag, in its role colour when colour is on (§18.2.1: the text tag
    /// is always there, colour only reinforces it).
    fn paint_tag(&self, level: Level) -> String {
        if !self.color {
            return level.tag().to_owned();
        }
        let role = match level {
            Level::Info => self.theme.info,
            Level::Ok => self.theme.success,
            Level::Warn => self.theme.warning,
            Level::Error => self.theme.error,
        };
        format!("{}{}\x1b[0m", crate::theme::ansi_fg(role), level.tag())
    }

    /// Emit the payload on stdout. `records` is the list form used by
    /// `--format jsonl`; `--fields` trims each record object.
    pub fn emit<T: Serialize>(&self, command: &str, data: &T, dry_run: bool, human: &str) {
        let mut sink = std::io::stdout().lock();
        match self.format {
            Format::Json => {
                let value = self.trimmed(data);
                let env = Response {
                    metadata: Metadata {
                        tool: env!("CARGO_PKG_NAME"),
                        version: env!("CARGO_PKG_VERSION"),
                        command: command.to_owned(),
                        timestamp: now_utc(),
                        tool_agent: detect_tool_agent(),
                        dry_run,
                        maintainer: MAINTAINER,
                        website: WEBSITE,
                    },
                    data: &value,
                };
                match serde_json::to_string(&env) {
                    Ok(s) => {
                        let _ = writeln!(sink, "{s}");
                    }
                    Err(e) => self.say(Level::Error, &format!("cannot serialize output: {e}")),
                }
            }
            Format::Jsonl => match self.trimmed(data) {
                serde_json::Value::Array(items) => {
                    for item in items {
                        let _ = writeln!(sink, "{item}");
                    }
                }
                other => {
                    let _ = writeln!(sink, "{other}");
                }
            },
            Format::Human | Format::Explore => {
                let _ = write!(sink, "{human}");
            }
        }
    }

    /// `--fields`: keep only the named keys of every record object.
    fn trimmed<T: Serialize>(&self, data: &T) -> serde_json::Value {
        let value = serde_json::to_value(data).unwrap_or(serde_json::Value::Null);
        match &self.fields {
            Some(fields) => trim_fields(value, fields),
            None => value,
        }
    }

    /// Emit a structured error and return its exit code.
    pub fn fail(&self, err: &AppError) -> i32 {
        let mut sink = std::io::stderr().lock();
        if self.machine() {
            let obj = serde_json::json!({ "error": err });
            let _ = writeln!(sink, "{obj}");
        } else {
            let tag = self.paint_tag(Level::Error);
            let _ = writeln!(sink, "{tag} {}", err.message);
            if let Some(h) = &err.hint {
                let _ = writeln!(sink, "       try: {h}");
            }
        }
        err.exit_code
    }
}

/// Keep only `fields` in each object of an array (or in a lone object, or in
/// the array under a `records`/`desktops`/`actions` key).
pub fn trim_fields(value: serde_json::Value, fields: &[String]) -> serde_json::Value {
    use serde_json::Value;
    let keep = |v: Value| match v {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(k, _)| fields.iter().any(|f| f == k))
                .collect(),
        ),
        other => other,
    };
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(keep).collect()),
        other => keep(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_detection_is_presence_based() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        assert!(agent_from(env(&[(
            "AI_AGENT",
            "claude-code_2-1-218_agent"
        )])));
        assert!(agent_from(env(&[("AGENT", "goose")])));
        assert!(agent_from(env(&[("CI", "true")])));
        assert!(!agent_from(env(&[("CI", "false")])));
        assert!(!agent_from(env(&[("CI", "0")])));
        assert!(!agent_from(env(&[("AI_AGENT", "")])));
        assert!(!agent_from(env(&[("CLAUDECODE", "1")])));
    }

    #[test]
    fn fields_trim_records() {
        let v = serde_json::json!([{"name": "a", "bytes": 1}, {"name": "b", "bytes": 2}]);
        let t = trim_fields(v, &["name".to_owned()]);
        assert_eq!(t, serde_json::json!([{"name": "a"}, {"name": "b"}]));
    }

    #[test]
    fn timestamps_are_utc_z() {
        let t = now_utc();
        assert!(t.ends_with('Z'), "{t}");
        assert!(!t.contains('.'), "{t}");
    }
}

// Rust guideline compliant 2026-05-18
