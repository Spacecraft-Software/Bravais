// SPDX-License-Identifier: GPL-3.0-or-later
//
// The command line: nouns, verbs and global flags (CLI Standard §2, §3), and
// the short forms a person may type instead.
//
// The schema (schema.rs) is derived from these types, so a flag added here
// reaches `schema`, `describe` and `--help` without a second edit.

use std::ffi::OsString;

use clap::{CommandFactory, Parser, Subcommand};

use crate::entry::{self, Origin};
use crate::output::{ColorWhen, Format};
use crate::schema;

pub const ABOUT: &str = "Find duplicate application-menu entries and keep one of each, in every desktop session, reversibly.";

/// Longest name or ID accepted on the command line (a file name's limit).
pub const MAX_ARG: usize = 255;

fn argument(s: &str) -> Result<String, String> {
    if s.is_empty() || s.len() > MAX_ARG {
        Err(format!("must be 1 to {MAX_ARG} bytes long"))
    } else if s.chars().any(char::is_control) {
        Err("control characters are not allowed".to_owned())
    } else {
        Ok(s.to_owned())
    }
}

/// An entry ID, with or without its `.desktop` ending.
fn entry_id(s: &str) -> Result<String, String> {
    let s = argument(s)?;
    let id = if s.ends_with(".desktop") {
        s
    } else {
        format!("{s}.desktop")
    };
    if entry::valid_id(&id) {
        Ok(id)
    } else {
        Err("not a desktop entry ID (a file name such as `codium.desktop`)".to_owned())
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "steelbore-menu",
    version,
    // §15.2: --version carries the maintainer and the project URL.
    long_version = concat!(
        env!("CARGO_PKG_VERSION"), "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        "Copyright (C) 2026 Mohamed Hammad & Spacecraft Software  |  License: GPL-3.0-or-later\n",
        env!("STEELBORE_OS_URL")
    ),
    about = ABOUT,
    after_help = concat!(
        "EXAMPLES:\n",
        "  steelbore-menu duplicate list                  What shows twice, and why\n",
        "  steelbore-menu duplicate list --json           The same, as JSON\n",
        "  steelbore-menu duplicate list -E               Browse it\n",
        "  steelbore-menu duplicate apply --dry-run       What apply would change\n",
        "  steelbore-menu duplicate apply                 Keep one of each (asks first)\n",
        "  steelbore-menu entry keep 'Ion Fury.desktop'   Keep this one, hide its namesakes\n",
        "  steelbore-menu entry restore fury.desktop      Bring a hidden entry back\n",
        "\n",
        "SHORT FORMS:\n",
        "  duplicates = duplicate list    fix  = duplicate apply    allow = duplicate allow\n",
        "  list = entry list    keep = entry keep    hide = entry hide    undo = entry restore\n",
        "\n",
        "Nothing is deleted: hidden entries stay installed, and your own launcher files are\n",
        "backed up in ~/.local/share/steelbore-menu/backup. The manual is `info steelbore-menu`.\n",
        "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        env!("STEELBORE_OS_URL")
    )
)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "this IS the global flag surface the CLI Standard fixes; enums would only rename the same switches"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Noun,

    /// Emit machine-readable JSON (alias for --format json)
    #[arg(long, global = true, conflicts_with_all = ["format", "explore"])]
    pub json: bool,

    /// Output format; the last four are for `schema` only
    #[arg(long, global = true, value_enum)]
    pub format: Option<Format>,

    /// Browse the records interactively (alias for --format explore)
    #[arg(short = 'E', global = true, conflicts_with = "format")]
    pub explore: bool,

    /// Restrict the records to these fields (comma-separated)
    #[arg(long, global = true, value_delimiter = ',')]
    pub fields: Vec<String>,

    /// End records with NUL instead of a newline
    #[arg(long, short = '0', global = true)]
    pub print0: bool,

    /// Report what would change and change nothing
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Do not ask before changing anything
    #[arg(long, visible_alias = "force", global = true)]
    pub yes: bool,

    /// Colour policy
    #[arg(long, global = true, value_enum, default_value = "auto")]
    pub color: ColorWhen,

    /// Disable colour (equivalent to --color never)
    #[arg(long, global = true)]
    pub no_color: bool,

    /// Theme slug, e.g. steelbore-blue; an unknown one falls through to the
    /// system theme
    #[arg(long, global = true, value_name = "SLUG", value_parser = argument)]
    pub theme: Option<String>,

    /// Accessible mode: one `field: value` per line, high contrast, no
    /// interactive screen
    #[arg(long, global = true, overrides_with = "no_accessible")]
    pub accessible: bool,

    /// Turn accessible mode off, whatever the environment says
    #[arg(long, global = true)]
    pub no_accessible: bool,

    /// Accepted for the CLI Standard; every time shown is already absolute UTC
    #[arg(long, global = true)]
    pub absolute_time: bool,

    /// Lower the severity floor to info
    #[arg(long, short, global = true, conflicts_with = "quiet")]
    pub verbose: bool,

    /// Raise the severity floor to errors only
    #[arg(long, short, global = true)]
    pub quiet: bool,
}

#[derive(Subcommand, Debug)]
pub enum Noun {
    /// Menu entries, one at a time
    #[command(subcommand)]
    Entry(EntryVerb),
    /// Names that some desktop lists more than once
    #[command(subcommand)]
    Duplicate(DuplicateVerb),
    /// Emit the JSON Schema of the command surface
    Schema {
        /// Only the commands of this noun
        #[arg(value_parser = argument)]
        noun: Option<String>,
        /// Only this command
        #[arg(value_parser = argument, requires = "noun")]
        verb: Option<String>,
    },
    /// Emit a compact capability manifest
    Describe,
}

#[derive(Subcommand, Debug)]
pub enum EntryVerb {
    /// Show menu entries
    List {
        /// Only entries that can no longer start
        #[arg(long)]
        broken: bool,
        /// Only entries this tool has hidden
        #[arg(long)]
        hidden: bool,
    },
    /// Keep this entry and hide every other one with its name
    Keep {
        /// Desktop entry ID, from `duplicate list`
        #[arg(value_parser = entry_id)]
        id: String,
    },
    /// Hide entries, whether or not they have a duplicate
    Hide {
        /// Desktop entry IDs, from `entry list`
        #[arg(required = true, value_parser = entry_id)]
        ids: Vec<String>,
    },
    /// Bring hidden entries back
    Restore {
        /// Desktop entry IDs, from `entry list --hidden`
        #[arg(value_parser = entry_id, required_unless_present = "all", conflicts_with = "all")]
        ids: Vec<String>,
        /// Every hidden entry
        #[arg(long)]
        all: bool,
    },
    /// Put earlier decisions back in place after updates; decides nothing new
    Sync {
        /// Send a desktop notification when there are new duplicates
        #[arg(long)]
        notify: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum DuplicateVerb {
    /// Show the names that some desktop lists more than once
    List,
    /// Keep one entry of each application and hide its duplicates
    ///
    /// Entries that share only a name are listed by `duplicate list` and left
    /// alone here, because they may be different programs; decide those with
    /// `entry keep`.
    Apply {
        /// Application names, in any case (default: every duplicate)
        #[arg(value_parser = argument)]
        names: Vec<String>,
        /// Keep the copy from this source when there is a working one
        #[arg(long, value_enum)]
        prefer: Option<Origin>,
    },
    /// Leave the duplicates of these names alone
    Allow {
        /// Application names, in any case
        #[arg(required = true, value_parser = argument)]
        names: Vec<String>,
        /// Stop allowing them
        #[arg(long)]
        remove: bool,
    },
}

/// Short forms, for people. They are expanded before parsing, so no output,
/// schema or manifest ever shows one (CLI Standard §3).
const SHORT: [(&str, [&str; 2]); 7] = [
    ("list", ["entry", "list"]),
    ("keep", ["entry", "keep"]),
    ("hide", ["entry", "hide"]),
    ("undo", ["entry", "restore"]),
    ("duplicates", ["duplicate", "list"]),
    ("fix", ["duplicate", "apply"]),
    ("allow", ["duplicate", "allow"]),
];

/// Global options whose value is the next argument.
const TAKES_VALUE: [&str; 4] = ["--format", "--fields", "--color", "--theme"];

/// Replace a short form with its noun and verb. Only the first word that is
/// not an option is looked at.
pub fn expand(args: Vec<OsString>) -> Vec<OsString> {
    let mut at = 1;
    while let Some(word) = args.get(at).and_then(|a| a.to_str()) {
        if TAKES_VALUE.contains(&word) {
            at += 2;
        } else if word.starts_with('-') {
            at += 1;
        } else {
            let Some((_, full)) = SHORT.iter().find(|(short, _)| *short == word) else {
                break;
            };
            let mut out = args;
            out.splice(at..=at, full.map(OsString::from));
            return out;
        }
    }
    args
}

/// The parser, with each command's examples and the project footer added to
/// its `--help` from the table the schema uses.
pub fn command() -> clap::Command {
    let mut root = Cli::command();
    for c in schema::COMMANDS {
        let mut help = String::from("EXAMPLES:\n");
        for (example, about) in c.examples {
            help.push_str("  ");
            help.push_str(example);
            help.push_str("\n      ");
            help.push_str(about);
            help.push('\n');
        }
        help.push_str("\nMaintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n");
        help.push_str(env!("STEELBORE_OS_URL"));
        root = if c.verb.is_empty() {
            root.mut_subcommand(c.noun, |s| s.after_help(help))
        } else {
            root.mut_subcommand(c.noun, |s| s.mut_subcommand(c.verb, |v| v.after_help(help)))
        };
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expanded(line: &str) -> String {
        let args = line.split(' ').map(OsString::from).collect();
        let words: Vec<String> = expand(args)
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        words.join(" ")
    }

    #[test]
    fn the_flag_surface_is_well_formed() {
        command().debug_assert();
    }

    #[test]
    fn short_forms_expand_only_as_the_command() {
        assert_eq!(expanded("m fix --yes"), "m duplicate apply --yes");
        assert_eq!(
            expanded("m --format csv -q list"),
            "m --format csv -q entry list"
        );
        assert_eq!(expanded("m entry keep list"), "m entry keep list");
        assert_eq!(expanded("m --theme list"), "m --theme list");
    }

    #[test]
    fn an_id_may_leave_out_its_ending() {
        assert_eq!(entry_id("codium").as_deref(), Ok("codium.desktop"));
        assert!(entry_id("../x").is_err());
        assert!(argument("a\u{1b}[31m").is_err());
    }
}
