// SPDX-License-Identifier: GPL-3.0-or-later
//
// The command line: nouns, verbs and global flags (CLI Standard §2, §3), and
// the short forms a person may type instead.
//
// The schema (schema.rs) is derived from these types, so a flag added here
// reaches `schema`, `describe` and `--help` without a second edit.

use std::ffi::OsString;

use clap::{CommandFactory, Parser, Subcommand};

use crate::output::{ColorWhen, Format};
use crate::schema;

pub const ABOUT: &str = "Show which application opens each file and link type, and choose it live in every desktop session.";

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

#[derive(Parser, Debug)]
#[command(
    name = "steelbore-defaults",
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
        "  steelbore-defaults type list --unset --browsers   What a browser may open by accident\n",
        "  steelbore-defaults type list --json               Every type, as JSON\n",
        "  steelbore-defaults type get .pdf                  Which applications can open PDF files\n",
        "  steelbore-defaults type set .pdf okular           Open them with Okular from now on\n",
        "  steelbore-defaults type set browser firefox       Change the default browser\n",
        "  steelbore-defaults type reset .pdf                Go back to what the system declares\n",
        "\n",
        "A TARGET is a type (application/pdf), a file extension (.pdf), a link scheme (mailto:)\n",
        "or a role (pdfViewer, browser, editor).\n",
        "\n",
        "SHORT FORMS:\n",
        "  audit = type list --unset --browsers    list = type list    get = type get\n",
        "  set = type set    reset = type reset    apps = app list    browsers = app list --browsers\n",
        "\n",
        "Changes count at once, in every session. For the declared default of a role use `app set`\n",
        "in Nushell and rebuild. The manual is `info steelbore-defaults`.\n",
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
    /// File and link types, and what opens them
    #[command(subcommand)]
    Type(TypeVerb),
    /// Installed applications
    #[command(subcommand)]
    App(AppVerb),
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
pub enum TypeVerb {
    /// Show each type, what opens it, and what else claims it
    List {
        /// Only types without a working default
        #[arg(long)]
        unset: bool,
        /// Only types a web browser claims
        #[arg(long)]
        browsers: bool,
        /// Only the types of this role
        #[arg(long, value_parser = argument)]
        role: Option<String>,
        /// Only types this application claims or opens
        #[arg(long, value_parser = argument)]
        app: Option<String>,
    },
    /// Show the applications that can open a type
    Get {
        /// A type, .extension, scheme: or role
        #[arg(value_parser = argument)]
        target: String,
    },
    /// Choose the application that opens a type, or every type of a role
    Set {
        /// A type, .extension, scheme: or role
        #[arg(value_parser = argument)]
        target: String,
        /// A desktop entry ID, a registry slug or a name, from `app list`
        #[arg(value_parser = argument)]
        app: String,
        /// Only until the next rebuild or restart
        #[arg(long)]
        temporary: bool,
    },
    /// Take choices back, so that the system's default counts again
    Reset {
        /// Types, .extensions, schemes: or roles
        #[arg(value_parser = argument, required_unless_present = "all", conflicts_with = "all")]
        targets: Vec<String>,
        /// Every choice
        #[arg(long)]
        all: bool,
        /// Only choices made with --temporary
        #[arg(long)]
        temporary: bool,
    },
    /// Drop temporary choices, and those a newer declaration replaces
    ///
    /// A rebuild runs this. It decides nothing new.
    Sync,
}

#[derive(Subcommand, Debug)]
pub enum AppVerb {
    /// Show applications that open files or links
    List {
        /// Only web browsers
        #[arg(long)]
        browsers: bool,
    },
}

/// Short forms, for people. They are expanded before parsing, so no output,
/// schema or manifest ever shows one (CLI Standard §3).
const SHORT: [(&str, &[&str]); 7] = [
    ("audit", &["type", "list", "--unset", "--browsers"]),
    ("list", &["type", "list"]),
    ("get", &["type", "get"]),
    ("set", &["type", "set"]),
    ("reset", &["type", "reset"]),
    ("apps", &["app", "list"]),
    ("browsers", &["app", "list", "--browsers"]),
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
            out.splice(at..=at, full.iter().map(OsString::from));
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
        assert_eq!(expanded("d audit -q"), "d type list --unset --browsers -q");
        assert_eq!(
            expanded("d --format csv -q list"),
            "d --format csv -q type list"
        );
        assert_eq!(expanded("d type get list"), "d type get list");
        assert_eq!(expanded("d --theme list"), "d --theme list");
    }

    #[test]
    fn control_characters_stop_at_the_door() {
        assert!(argument("a\u{1b}[31m").is_err());
        assert!(argument("").is_err());
    }
}
