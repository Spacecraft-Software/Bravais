// SPDX-License-Identifier: GPL-3.0-or-later
//
// The TUI's help panel (`?` or F1): what it says and how it is laid out.
//
// Four sections in one scrollable list -- the TUI's keys, this run's flags
// and environment, every flag, and what the Tasks marks mean. The keys come
// from one table (`KEYS`); the flags are read from the same clap definitions
// as `--help`, under the same headings, so neither can fall out of date.
//
// This module only decides the text and wraps it to a width; `ui` styles and
// draws it, since the palette lives there.
//
// Rust guideline compliant 2026-05-18

use std::fmt::Write as _;

use unicode_width::UnicodeWidthStr;

/// One key of the TUI and what it does.
#[derive(Debug, Clone, Copy)]
pub struct Key {
    pub keys: &'static str,
    pub action: &'static str,
}

/// Every key the TUI answers outside the help panel, in the order the
/// Keys section lists them.
pub const KEYS: &[Key] = &[
    Key {
        keys: "? / F1",
        action: "Open this help",
    },
    Key {
        keys: "Tab",
        action: "Move the focus between Tasks and Output",
    },
    Key {
        keys: "Up/Down, j/k",
        action: "Select a task (Tasks), or scroll one row (Output)",
    },
    Key {
        keys: "PgUp/PgDn, Ctrl+B/F",
        action: "Scroll ten rows",
    },
    Key {
        keys: "Home/End, g/G",
        action: "First or last task; the top of the log, or back to following new output",
    },
    Key {
        keys: "Left/Right, h/l",
        action: "Pan wide table rows",
    },
    Key {
        keys: "y",
        action: "Copy the selected task or the log (OSC 52, where the terminal allows it)",
    },
    Key {
        keys: "Ctrl+L",
        action: "Repaint the screen",
    },
    Key {
        keys: "q, Esc, Ctrl+C",
        action: "Stop the run, without asking; a detached Flatpak update keeps going",
    },
];

/// The keys inside the help panel.
pub const HELP_KEYS: &[Key] = &[
    Key {
        keys: "?, Esc, q, F1",
        action: "Close the help (the run is never stopped from here)",
    },
    Key {
        keys: "1 2 3 4",
        action: "Jump to a section",
    },
    Key {
        keys: "Up/Down, PgUp/PgDn",
        action: "Scroll",
    },
    Key {
        keys: "g/G",
        action: "Top or bottom",
    },
    Key {
        keys: "Ctrl+C",
        action: "Stop the run",
    },
];

/// Environment variables that change what a run does; the This run section
/// shows the ones that are set. None of them holds a secret.
const ENV: &[&str] = &[
    "PREFLIGHT_PRIVILEGE_TOOL",
    "SPACECRAFT_A11Y",
    "SPACECRAFT_TERM_PROTOCOLS",
    "NO_COLOR",
];

/// The order of the flag groups; any other heading follows them.
const HEADINGS: &[&str] = &["Rebuild", "Updates", "Maintenance", "Output"];

/// Columns the name column takes in a two-column entry.
const NAME_COLUMN: usize = 24;

/// Narrowest description column worth keeping beside the names; below it
/// an entry is stacked instead (name row, then its description indented).
const MIN_DESCRIPTION: usize = 24;

/// Indent of a stacked entry's description.
const STACK_INDENT: usize = 4;

/// One flag as the All flags section lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flag {
    pub heading: String,
    /// The short and long names with the value, e.g. `-b, --branch <NAME>`.
    pub names: String,
    /// The one-line help, with visible aliases appended.
    pub help: String,
}

/// Reads every visible flag of `cmd` (help and version excepted), grouped
/// under its help heading in [`HEADINGS`] order.
pub fn flags(cmd: &clap::Command) -> Vec<Flag> {
    let mut out: Vec<Flag> = cmd
        .get_arguments()
        .filter(|a| !a.is_hide_set())
        .filter_map(|a| {
            let long = a.get_long()?;
            if long == "help" || long == "version" {
                return None;
            }
            let mut names = a.get_short().map(|s| format!("-{s}, ")).unwrap_or_default();
            names.push_str("--");
            names.push_str(long);
            if a.get_action().takes_values() {
                let value = a
                    .get_value_names()
                    .and_then(|v| v.first())
                    .map_or_else(|| long.to_uppercase(), ToString::to_string);
                let _ = write!(names, " <{value}>");
            }
            let mut help = a
                .get_help()
                .map(ToString::to_string)
                .unwrap_or_default()
                .lines()
                .next()
                .unwrap_or_default()
                .to_owned();
            let aliases: Vec<String> = a
                .get_visible_aliases()
                .unwrap_or_default()
                .into_iter()
                .map(|l| format!("--{l}"))
                .collect();
            if !aliases.is_empty() {
                let _ = write!(help, " (also {})", aliases.join(", "));
            }
            Some(Flag {
                heading: a.get_help_heading().unwrap_or("Options").to_owned(),
                names,
                help,
            })
        })
        .collect();
    let rank = |h: &str| {
        HEADINGS
            .iter()
            .position(|x| *x == h)
            .unwrap_or(HEADINGS.len())
    };
    // Stable: flags keep their definition order within a heading.
    out.sort_by_key(|f| rank(&f.heading));
    out
}

/// What a row of the panel is, so `ui` can style it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A section title, e.g. `1  Keys`.
    Section,
    /// A group within a section, e.g. a flag heading.
    Group,
    /// A key or flag name, with its description after it on the same row.
    Name,
    /// Description text, a continuation row, or a plain line.
    Text,
    /// A quieter note.
    Note,
    Blank,
}

/// One screen row: its kind, and for a [`Kind::Name`] row the width of the
/// name part (the rest of the row is its description).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    pub text: String,
    pub name_width: usize,
}

impl Row {
    fn new(kind: Kind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            name_width: 0,
        }
    }
}

/// What the This run and Tasks sections need from the running TUI.
#[derive(Debug, Clone, Default)]
pub struct RunFacts {
    /// The arguments Preflight was started with, after the program name.
    pub args: Vec<String>,
    /// `NAME=value` for each variable in [`ENV`] that is set.
    pub env: Vec<String>,
    /// Where this run's full log is written, when it is.
    pub log_path: Option<String>,
    /// Mark the Tasks list uses for: pending, running, ok, skipped, failed.
    pub marks: [&'static str; 5],
}

impl RunFacts {
    /// Reads the arguments and the environment of this process.
    pub fn from_process(log_path: Option<String>, ascii: bool) -> Self {
        let env = ENV
            .iter()
            .filter_map(|name| {
                std::env::var_os(name).map(|v| format!("{name}={}", v.to_string_lossy()))
            })
            .collect();
        let marks = if ascii {
            [".", "|", "[OK]", "[-]", "[!]"]
        } else {
            ["·", "⠋", "✓", "–", "✗"]
        };
        Self {
            args: std::env::args().skip(1).collect(),
            env,
            log_path,
            marks,
        }
    }
}

/// The panel's content, wrapped to `width` columns, and the row each of the
/// four sections starts on (for the `1`–`4` jumps).
pub fn layout(flags: &[Flag], facts: &RunFacts, width: usize) -> (Vec<Row>, [usize; 4]) {
    let width = width.max(20);
    let mut rows = Vec::new();
    let mut starts = [0; 4];

    starts[0] = rows.len();
    rows.push(Row::new(Kind::Section, "1  Keys"));
    for k in KEYS {
        entry(&mut rows, k.keys, k.action, width);
    }
    rows.push(Row::new(Kind::Blank, ""));
    rows.push(Row::new(Kind::Group, "In this help"));
    for k in HELP_KEYS {
        entry(&mut rows, k.keys, k.action, width);
    }

    rows.push(Row::new(Kind::Blank, ""));
    starts[1] = rows.len();
    rows.push(Row::new(Kind::Section, "2  This run"));
    let given = if facts.args.is_empty() {
        "(none: a full rebuild)".to_owned()
    } else {
        facts.args.join(" ")
    };
    entry(&mut rows, "Flags given", &given, width);
    let env = if facts.env.is_empty() {
        "(none set)".to_owned()
    } else {
        facts.env.join(", ")
    };
    entry(&mut rows, "Environment", &env, width);
    wrap_into(
        &mut rows,
        Kind::Note,
        "Section 3 says what each flag does; `preflight --help` shows the same list with examples.",
        width,
        0,
    );

    rows.push(Row::new(Kind::Blank, ""));
    starts[2] = rows.len();
    rows.push(Row::new(Kind::Section, "3  All flags"));
    let mut heading: Option<&str> = None;
    for f in flags {
        if heading != Some(f.heading.as_str()) {
            if heading.is_some() {
                rows.push(Row::new(Kind::Blank, ""));
            }
            rows.push(Row::new(Kind::Group, f.heading.clone()));
            heading = Some(f.heading.as_str());
        }
        entry(&mut rows, &f.names, &f.help, width);
    }

    rows.push(Row::new(Kind::Blank, ""));
    starts[3] = rows.len();
    rows.push(Row::new(Kind::Section, "4  Tasks"));
    let [pending, running, ok, skipped, failed] = facts.marks;
    for (mark, meaning) in [
        (pending, "Not started yet"),
        (running, "Running now, with its time so far"),
        (ok, "Done"),
        (
            skipped,
            "Skipped: a flag turned it off, or nothing needed doing",
        ),
        (
            failed,
            "Failed: the summary after the TUI closes shows its last log lines",
        ),
    ] {
        entry(&mut rows, mark, meaning, width);
    }
    if let Some(path) = &facts.log_path {
        entry(&mut rows, "Full log", path, width);
    }
    (rows, starts)
}

/// A name and its description: side by side when both fit, else the name on
/// its own row with the description indented under it.
fn entry(rows: &mut Vec<Row>, name: &str, description: &str, width: usize) {
    let name_cols = name.width();
    if name_cols + 2 <= NAME_COLUMN && width >= NAME_COLUMN + MIN_DESCRIPTION {
        let mut wrapped = wrap(description, width - NAME_COLUMN).into_iter();
        let first = wrapped.next().unwrap_or_default();
        let pad = " ".repeat(NAME_COLUMN - name_cols);
        rows.push(Row {
            kind: Kind::Name,
            text: format!("{name}{pad}{first}"),
            name_width: NAME_COLUMN,
        });
        for line in wrapped {
            rows.push(Row::new(
                Kind::Text,
                format!("{}{line}", " ".repeat(NAME_COLUMN)),
            ));
        }
    } else {
        // A name wider than the panel (a flag and its value, on a very
        // narrow terminal) wraps at its spaces too.
        for part in wrap(name, width) {
            let name_width = part.width();
            rows.push(Row {
                kind: Kind::Name,
                text: part,
                name_width,
            });
        }
        wrap_into(rows, Kind::Text, description, width, STACK_INDENT);
    }
}

fn wrap_into(rows: &mut Vec<Row>, kind: Kind, text: &str, width: usize, indent: usize) {
    let pad = " ".repeat(indent);
    for line in wrap(text, width.saturating_sub(indent).max(10)) {
        // A word too long for the indented column keeps the panel's width
        // by giving up its indent.
        let pad = if line.width() + indent > width {
            ""
        } else {
            pad.as_str()
        };
        rows.push(Row::new(kind, format!("{pad}{line}")));
    }
}

/// Greedy word wrap by display width; a word wider than `width` gets a row
/// of its own rather than being split.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let fits = line.is_empty() || line.width() + 1 + word.width() <= width;
        if !fits {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

/// The help panel's state inside the TUI.
#[derive(Debug, Default)]
pub struct Help {
    pub open: bool,
    /// First row shown.
    pub scroll: usize,
    /// Rows and visible height at the last frame, and where each section
    /// starts; the keys need them to clamp and to jump.
    pub rows: usize,
    pub height: usize,
    pub starts: [usize; 4],
    pub flags: Vec<Flag>,
    pub facts: RunFacts,
}

impl Help {
    pub fn new(flags: Vec<Flag>, facts: RunFacts) -> Self {
        Self {
            flags,
            facts,
            ..Self::default()
        }
    }

    /// The last row the view can start on.
    pub const fn max_scroll(&self) -> usize {
        self.rows.saturating_sub(self.height)
    }

    pub fn scroll_by(&mut self, delta: isize) {
        self.scroll = self
            .scroll
            .saturating_add_signed(delta)
            .min(self.max_scroll());
    }

    /// Show section `n` (0-based) at the top of the panel.
    pub fn jump(&mut self, n: usize) {
        if let Some(&row) = self.starts.get(n) {
            self.scroll = row.min(self.max_scroll());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd() -> clap::Command {
        crate::cli_command()
    }

    #[test]
    fn every_flag_of_help_is_listed() {
        let listed = flags(&cmd());
        for a in cmd().get_arguments().filter(|a| !a.is_hide_set()) {
            let Some(long) = a.get_long() else { continue };
            if long == "help" || long == "version" {
                continue;
            }
            assert!(
                listed
                    .iter()
                    .any(|f| f.names.contains(&format!("--{long}"))),
                "--{long} missing from the help panel"
            );
        }
    }

    #[test]
    fn flags_come_grouped_in_heading_order() {
        let headings: Vec<String> = flags(&cmd()).into_iter().map(|f| f.heading).collect();
        let mut seen: Vec<&str> = Vec::new();
        for h in &headings {
            if seen.last() != Some(&h.as_str()) {
                assert!(!seen.contains(&h.as_str()), "{h} split into two runs");
                seen.push(h);
            }
        }
        assert_eq!(
            seen, HEADINGS,
            "every flag sits under one of the four headings"
        );
    }

    #[test]
    fn aliases_and_values_are_shown() {
        let f = flags(&cmd());
        let branch = f.iter().find(|f| f.names.contains("--branch")).unwrap();
        assert_eq!(branch.names, "-b, --branch <NAME>");
        let all = f.iter().find(|f| f.names == "--update-all").unwrap();
        assert!(all.help.contains("--full-update"), "{}", all.help);
    }

    #[test]
    fn no_row_is_wider_than_the_panel() {
        let facts = RunFacts::from_process(Some("/tmp/x.log".into()), false);
        for width in [20, 38, 56, 76, 120] {
            let (rows, starts) = layout(&flags(&cmd()), &facts, width);
            for r in &rows {
                // A single word longer than the width is allowed its own row.
                let words_fit = r.text.split_whitespace().all(|w| w.width() <= width);
                assert!(
                    r.text.width() <= width || !words_fit,
                    "{width}: {:?} is {} wide",
                    r.text,
                    r.text.width()
                );
            }
            assert!(starts.windows(2).all(|w| w[0] < w[1]), "{starts:?}");
            assert_eq!(rows[starts[2]].text, "3  All flags");
        }
    }

    #[test]
    fn scrolling_stays_in_range() {
        let mut h = Help {
            rows: 50,
            height: 20,
            starts: [0, 12, 20, 45],
            ..Help::default()
        };
        h.scroll_by(-5);
        assert_eq!(h.scroll, 0);
        h.scroll_by(100);
        assert_eq!(h.scroll, 30);
        h.jump(1);
        assert_eq!(h.scroll, 12);
        h.jump(3);
        assert_eq!(h.scroll, 30, "the last section stops at the bottom");
    }
}
