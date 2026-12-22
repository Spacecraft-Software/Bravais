// SPDX-License-Identifier: GPL-3.0-or-later
//
// Output plumbing for the Spacecraft Software CLI Standard: the `metadata` +
// `data` envelope, the structured error object, the severity ladder, and the
// mode-detection cascade that decides between them. Same shape as
// pkgs/preflight/src/output.rs; shaped.rs renders the `yaml` and `csv` forms
// and table.rs the human one. Colours are roles of the active theme (theme.rs,
// Standard §11.1, §11.6); none is named here.
//
// pkgs/steelbore-defaults links to this file, table.rs, shaped.rs and
// explore.rs, so nothing in them may name this tool.

use std::io::{IsTerminal, Write};
use std::sync::OnceLock;

use serde::Serialize;
use serde_json::Value;

use crate::shaped;
use crate::theme::{self, Role};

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
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dry_run: bool,
    pub maintainer: &'static str,
    pub website: &'static str,
}

pub const MAINTAINER: &str = "Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";
/// The project URL: lib/identity.nix `urls.home`, injected by build.rs.
pub const WEBSITE: &str = env!("STEELBORE_OS_URL");

impl<T: Serialize> Response<T> {
    pub fn new(data: T, dry_run: bool) -> Self {
        Self {
            metadata: Metadata {
                tool: env!("CARGO_PKG_NAME"),
                version: env!("CARGO_PKG_VERSION"),
                command: command().to_owned(),
                timestamp: now_utc(),
                tool_agent: detect_tool_agent(),
                dry_run,
                maintainer: MAINTAINER,
                website: WEBSITE,
            },
            data,
        }
    }
}

static COMMAND: OnceLock<String> = OnceLock::new();

/// Set once, from the expanded arguments: the invocation every envelope
/// reports.
pub fn set_command(line: String) {
    let _ = COMMAND.set(line);
}

pub fn command() -> &'static str {
    COMMAND.get().map_or(env!("CARGO_PKG_NAME"), String::as_str)
}

/// One word of a command line that can be pasted into a shell. Entry IDs and
/// names come from files any application may write, and hints are run as they
/// are, so nothing of one may reach a shell unquoted.
pub fn quote(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-./:=,+@%".contains(c));
    if plain {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// Text from a file, safe to show on a terminal: an escape sequence in an
/// application's name must not reach it.
pub fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { '\u{FFFD}' } else { c })
        .collect()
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
        if std::env::var_os(var).is_some_and(|v| !v.is_empty()) {
            return Some(var.to_ascii_lowercase().replace('_', "-"));
        }
    }
    None
}

/// Canonical exit codes (CLI Standard §4). The `schema` command
/// publishes this table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Exit {
    Failure = 1,
    Usage = 2,
    NotFound = 3,
    Permission = 4,
    /// The record file is damaged, or a name fits more than one thing.
    Conflict = 5,
}

/// Structured error object (CLI Standard §8). `hint` carries a command the
/// caller can run verbatim.
#[derive(Debug, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub exit_code: u8,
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
    ) -> Self {
        Self {
            code,
            exit_code: exit as u8,
            message: message.into(),
            hint: hint.into(),
            timestamp: now_utc(),
            command: command().to_owned(),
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
    /// Interactive full-screen view
    Explore,
    /// `schema` as Anthropic tool definitions
    Anthropic,
    /// `schema` as OpenAI strict functions
    Openai,
    /// `schema` as Gemini function declarations
    Gemini,
    /// `schema` as an MCP tool list
    Mcp,
}

impl Format {
    /// Forms only `schema` has.
    pub const fn provider(self) -> bool {
        matches!(
            self,
            Self::Anthropic | Self::Openai | Self::Gemini | Self::Mcp
        )
    }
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

    const fn role(self) -> Role {
        match self {
            Self::Info => Role::Structure,
            Self::Ok => Role::Success,
            Self::Warn => Role::Warning,
            Self::Error => Role::Error,
        }
    }

    /// Errors and warnings are bold as well as coloured.
    fn sgr(self) -> String {
        let bold = if self >= Self::Warn { "\x1b[1m" } else { "" };
        format!("{bold}{}", theme::active().sgr(self.role()))
    }
}

/// How accessible mode was decided (Standard §18.1), highest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A11ySource {
    Flag,
    Env,
    Config,
    Hint,
    Default,
}

impl A11ySource {
    const fn name(self) -> &'static str {
        match self {
            Self::Flag => "--accessible / --no-accessible",
            Self::Env => "SPACECRAFT_A11Y",
            Self::Config => "settings file",
            Self::Hint => "NO_COLOR, TERM=dumb or GTK_MODULES",
            Self::Default => "default",
        }
    }
}

pub fn resolve_a11y(
    flag: Option<bool>,
    env: Option<bool>,
    config: Option<bool>,
    hint: bool,
) -> (bool, A11ySource) {
    if let Some(v) = flag {
        (v, A11ySource::Flag)
    } else if let Some(v) = env {
        (v, A11ySource::Env)
    } else if let Some(v) = config {
        (v, A11ySource::Config)
    } else if hint {
        (true, A11ySource::Hint)
    } else {
        // Silence never changes the default presentation.
        (false, A11ySource::Default)
    }
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn dumb_terminal() -> bool {
    var("TERM").as_deref() == Some("dumb")
}

fn a11y_env() -> Option<bool> {
    match var("SPACECRAFT_A11Y")?.trim() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

fn a11y_hint() -> bool {
    var("NO_COLOR").is_some()
        || dumb_terminal()
        || var("GTK_MODULES").is_some_and(|m| m.contains("gail:atk"))
}

/// The colour precedence of the CLI Standard; `None` leaves it to the
/// terminal check.
fn color_policy(when: ColorWhen, agent: bool) -> Option<bool> {
    match when {
        ColorWhen::Never => Some(false),
        ColorWhen::Always => Some(true),
        ColorWhen::Auto if agent => Some(false),
        ColorWhen::Auto if var("FORCE_COLOR").is_some() => Some(true),
        ColorWhen::Auto
            if var("NO_COLOR").is_some()
                || var("CLICOLOR").as_deref() == Some("0")
                || dumb_terminal() =>
        {
            Some(false)
        }
        ColorWhen::Auto => None,
    }
}

/// What the command line and the settings ask of the output.
#[derive(Debug, Clone)]
pub struct Request {
    pub format: Option<Format>,
    pub color: ColorWhen,
    pub verbose: bool,
    pub quiet: bool,
    pub print0: bool,
    pub theme: Option<String>,
    /// `--accessible` or `--no-accessible`.
    pub accessible: Option<bool>,
    /// The same from the settings file.
    pub config_accessible: Option<bool>,
}

/// Resolved output policy for one run.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is an independent output policy, resolved once at startup"
)]
pub struct Out {
    pub format: Format,
    /// Colour on stdout (tables) and on stderr (diagnostics).
    pub color: bool,
    pub color_err: bool,
    /// Severity floor: messages below this are dropped.
    pub floor: Level,
    /// End records with NUL instead of a newline (`--print0`).
    pub print0: bool,
    /// Standard §18 accessible mode: linear, one `field: value` per line.
    pub accessible: bool,
}

impl Out {
    /// The CLI Standard §5 detection cascade, first match wins. The agent
    /// check is PRESENCE-based: a live harness exports a descriptive string
    /// (`AI_AGENT=claude-code_…`), never just `1`.
    pub fn resolve(ask: &Request) -> Self {
        let agent = is_agent_env();
        let tty = std::io::stdout().is_terminal();
        let (accessible, a11y_source) = resolve_a11y(
            ask.accessible,
            a11y_env(),
            ask.config_accessible,
            a11y_hint(),
        );
        theme::install(theme::Active::resolve(&theme::Inputs::from_env(
            ask.theme.clone(),
            accessible,
        )));

        // Why the interactive view cannot open, and what is shown instead.
        let blocked = if is_agent_env() {
            Some(("an agent or CI is driving", Format::Json))
        } else if !tty || !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
            Some(("not at a terminal", Format::Json))
        } else if dumb_terminal() {
            Some(("the terminal is dumb", Format::Json))
        } else if accessible {
            Some(("accessible mode is on", Format::Human))
        } else {
            None
        };
        let format = match (ask.format, blocked) {
            (Some(Format::Explore), Some((_, instead))) => instead,
            (Some(f), _) => f,
            (None, _) if agent || !tty => Format::Json,
            (None, _) => Format::Human,
        };

        let human = format == Format::Human;
        let policy = color_policy(ask.color, agent);
        // Agent mode raises the floor to warn; explicit flags beat detection.
        let floor = if ask.quiet {
            Level::Error
        } else if ask.verbose {
            Level::Info
        } else if is_agent_var() {
            Level::Warn
        } else {
            Level::Ok
        };

        let out = Self {
            format,
            color: human && policy.unwrap_or(tty),
            color_err: human && policy.unwrap_or_else(|| std::io::stderr().is_terminal()),
            floor,
            print0: ask.print0,
            accessible,
        };
        if let (Some(Format::Explore), Some((reason, instead))) = (ask.format, blocked) {
            let shown = if instead == Format::Json {
                "json"
            } else {
                "human"
            };
            out.say_because(
                Level::Warn,
                "TUI_FALLBACK",
                &format!("interactive view unavailable; falling back to `--format {shown}`"),
                None,
                Some(reason),
            );
        }
        out.say(
            Level::Info,
            "ACCESSIBILITY",
            &format!(
                "accessible mode is {} ({})",
                if accessible { "on" } else { "off" },
                a11y_source.name()
            ),
            None,
        );
        let t = theme::active();
        out.say(
            Level::Info,
            "THEME",
            &format!("theme `{}` from {}", t.slug, t.source),
            None,
        );
        out
    }

    /// `text` in a role's colour, on stdout.
    pub fn paint(self, role: Role, text: &str) -> String {
        if self.color {
            format!("{}{text}\x1b[0m", theme::active().sgr(role))
        } else {
            text.to_owned()
        }
    }

    fn hint_line(self, hint: &str) -> String {
        if self.color_err {
            format!(
                "  {}hint: {}\x1b[0m",
                theme::active().sgr(Role::Accent),
                clean(hint)
            )
        } else {
            format!("  hint: {}", clean(hint))
        }
    }

    fn tagged(self, level: Level, msg: &str) -> String {
        if self.color_err {
            format!("{}{}\x1b[0m {}", level.sgr(), level.tag(), clean(msg))
        } else {
            format!("{} {}", level.tag(), clean(msg))
        }
    }

    /// Emit a diagnostic. Always stderr: stdout is data only. `hint` is a
    /// command that can be run as it is.
    pub fn say(self, level: Level, code: &str, msg: &str, hint: Option<&str>) {
        self.say_because(level, code, msg, hint, None);
    }

    fn say_because(
        self,
        level: Level,
        code: &str,
        msg: &str,
        hint: Option<&str>,
        reason: Option<&str>,
    ) {
        if level < self.floor {
            return;
        }
        let mut err = std::io::stderr().lock();
        if matches!(self.format, Format::Human | Format::Explore) {
            let because = reason.map(|r| format!(" ({r})")).unwrap_or_default();
            let _ = writeln!(err, "{}", self.tagged(level, &format!("{msg}{because}")));
            if let Some(h) = hint {
                let _ = writeln!(err, "{}", self.hint_line(h));
            }
        } else {
            let mut diagnostic = serde_json::json!({
                "severity": level.name(),
                "code": code,
                "message": msg,
                "timestamp": now_utc(),
                "command": command(),
            });
            for (key, value) in [("hint", hint), ("reason", reason)] {
                if let Some(v) = value {
                    diagnostic[key] = Value::from(v);
                }
            }
            let _ = writeln!(err, "{}", serde_json::json!({ "diagnostic": diagnostic }));
        }
    }

    /// Emit the payload on stdout. `human` is its rendering for a person.
    pub fn emit(self, data: &Value, dry_run: bool, human: &str) {
        let end = if self.print0 { '\0' } else { '\n' };
        let envelope = Response::new(data, dry_run);
        let text = match self.format {
            Format::Human if self.print0 => human.replace('\n', "\0"),
            Format::Human => human.to_owned(),
            Format::Jsonl => shaped::records(data)
                .iter()
                .flat_map(|r| [r.to_string(), end.to_string()])
                .collect(),
            Format::Yaml => shaped::yaml(&serde_json::to_value(&envelope).unwrap_or_default()),
            Format::Csv => {
                // CSV has no place for the envelope's metadata.
                if self.floor < Level::Error {
                    let metadata = serde_json::json!({ "metadata": envelope.metadata });
                    let _ = writeln!(std::io::stderr().lock(), "{metadata}");
                }
                shaped::csv(&shaped::records(data))
            }
            _ => serde_json::to_string(&envelope).map_or_else(|_| String::new(), |s| s + "\n"),
        };
        Self::raw(&text);
    }

    /// A closed pipe (`| head`) is not an error worth reporting.
    pub fn raw(text: &str) {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
    }

    /// Emit a structured error and return its exit code.
    pub fn fail(self, err: &AppError) -> u8 {
        let mut sink = std::io::stderr().lock();
        if matches!(self.format, Format::Human | Format::Explore) {
            let _ = writeln!(sink, "{}", self.tagged(Level::Error, &err.message));
            let _ = writeln!(sink, "{}", self.hint_line(&err.hint));
        } else {
            let _ = writeln!(sink, "{}", serde_json::json!({ "error": err }));
        }
        err.exit_code
    }
}

/// `AI_AGENT` or `AGENT` set to anything at all.
fn is_agent_var() -> bool {
    ["AI_AGENT", "AGENT"].into_iter().any(|v| {
        // Not `var`: a value that is not UTF-8 still counts.
        std::env::var_os(v).is_some_and(|val| !val.is_empty())
    })
}

/// An agent, or CI (which carries a value: `false` and `0` mean no).
pub fn is_agent_env() -> bool {
    is_agent_var() || var("CI").is_some_and(|v| v != "0" && v != "false")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hint_cannot_carry_a_second_command() {
        assert_eq!(quote("codium.desktop"), "codium.desktop");
        assert_eq!(quote("Ion Fury.desktop"), "'Ion Fury.desktop'");
        assert_eq!(quote("x'; rm -rf ~ #"), "'x'\\''; rm -rf ~ #'");
        assert_eq!(quote(""), "''");
    }

    #[test]
    fn escape_sequences_do_not_reach_the_terminal() {
        assert_eq!(clean("a\u{1b}]52;c;x\u{7}b"), "a\u{FFFD}]52;c;x\u{FFFD}b");
    }

    #[test]
    fn accessible_mode_follows_its_precedence() {
        let on = |f, e, c, h| resolve_a11y(f, e, c, h).0;
        assert!(!on(Some(false), Some(true), Some(true), true));
        assert!(on(None, Some(true), Some(false), false));
        assert!(!on(None, None, Some(false), true));
        assert!(on(None, None, None, true));
        assert!(!on(None, None, None, false));
    }

    #[test]
    fn timestamps_are_utc_with_z() {
        assert!(now_utc().ends_with('Z'));
    }
}
