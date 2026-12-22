// SPDX-License-Identifier: GPL-3.0-or-later
//
// sync-skills: rewrite `.github/skills/` from the `construct` revision pinned
// in flake.lock.
//
// `.github/skills/` is read by the GitHub Copilot coding agent, Copilot CLI
// and the VS Code / Visual Studio agent modes. Those runners get a plain
// `git clone` of this repo: they cannot follow a symlink into the Nix store,
// evaluate the `construct` flake input, or reach a local Construct checkout.
// So the skills are vendored as real files, and vendored files drift.
//
// This tool removes the drift by making `.github/skills/` a pure function of
// the `construct` rev already pinned in flake.lock. That is the same input as
// `~/.local/state/construct/pinned` (the Home Manager path), so the local and
// the cloud agents read byte-identical skills.
//
// The comparison is against `pinned`, NOT `~/.agents/skills`. That is a
// pointer, and `construct skill sync --build` can move it ahead of `pinned`
// between rebuilds. It only ever moves to a tree built from the LOCKED rev,
// so the two cannot diverge in content; if you ever change that, this tool's
// byte-identity claim is what breaks first, silently, while `--check` keeps
// passing.
//
// To move to a newer skill set: `nix flake update construct` (or
// `skills-sync`), then run this and commit both flake.lock and
// `.github/skills/`. Never hand-edit a file under `.github/skills/`: edit it
// in Construct and re-sync, or the next run silently reverts it.
//
// Progress goes to stderr; the result (a table, or the CLI Standard's
// `metadata` + `data` envelope with `--json`) to stdout.

mod lock;
mod tree;

use std::path::Path;
use std::process::ExitCode;
use std::sync::LazyLock;

use clap::{Parser, ValueEnum};
use serde::Serialize;

use lock::Pin;

const MAINTAINER: &str = "Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

const OS_URL: &str = match option_env!("STEELBORE_OS_URL") {
    Some(v) => v,
    None => "https://Bravais.SpacecraftSoftware.org/",
};

/// A file only a Bravais checkout carries: `git rev-parse` finds any
/// repository, and this must not rewrite someone else's.
const SENTINEL: &str = "pkgs/sync-skills/Cargo.toml";

const LOCK_FILE: &str = "flake.lock";
const VENDOR_DIR: &str = ".github/skills";

/// The vendored subset. Construct ships ~45 skills; the cloud agent matches a
/// request against every skill's `description` frontmatter, so a full mirror
/// is mostly context tax. These are the ones that fire on work that actually
/// happens in this repo: Nix modules, Nushell, the in-tree Rust packages, and
/// the CLI / theme / brand / Standard conventions.
const SKILLS: &[&str] = &[
    "microsoft-rust-guidelines", // every Rust crate under pkgs/*/ and bravais-mcp (upstream GPL-3.0-or-later OR MIT)
    "spacecraft-agentic-cli",    // AGENTS.md (the one context file) and harness settings
    "spacecraft-brand-guidelines", // house brand: palette role tokens + §12 typography
    "spacecraft-cli-preference", // rg over grep, eza over ls, …
    "spacecraft-cli-shell",      // Nushell vs POSIX syntax
    "spacecraft-cli-standard",   // dual-mode self-documenting CLI
    "spacecraft-document-format", // document deliverables
    "spacecraft-missing-pkg",    // packaging a missing dependency
    "spacecraft-nix-guidelines", // every modules/**.nix in this repo
    "spacecraft-nu-guidelines",  // users/mj/rebuild-classic.nu, the shell.nix defs
    "spacecraft-rust-guidelines", // house Rust style, pairs with the MS set
    "spacecraft-steelbore-standard", // The Steelbore Standard
    "spacecraft-theme-factory",  // lib/terminal-theme.nix emitters
];

// §15.2: --version carries the maintainer and the project URL.
static LONG_VERSION: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{}\nMaintained by {MAINTAINER}\n\
         Copyright (C) 2026 Mohamed Hammad & Spacecraft Software  |  License: GPL-3.0-or-later\n{OS_URL}",
        env!("CARGO_PKG_VERSION")
    )
});

static AFTER_HELP: LazyLock<String> = LazyLock::new(|| {
    format!(
        "EXAMPLES:\n\
         \x20 nix run .#sync-skills                   Rewrite .github/skills/ from the pinned rev\n\
         \x20 nix run .#sync-skills -- --check        Report drift, change nothing (the CI gate)\n\
         \x20 nix run .#sync-skills -- --check --json The standard envelope on stdout\n\
         \x20 nix run .#sync-skills -- describe       Flags, skills and exit codes as JSON\n\
         \n\
         Run it anywhere inside the Bravais checkout. After a rewrite, review with\n\
         `git diff --stat .github/skills/` and commit it with flake.lock.\n\
         \n\
         Maintained by {MAINTAINER}\n{OS_URL}"
    )
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    Human,
    Json,
}

/// Rewrite .github/skills/ from the Construct revision pinned in flake.lock.
#[derive(Debug, Parser)]
#[command(
    name = "sync-skills",
    version,
    long_version = LONG_VERSION.as_str(),
    after_help = AFTER_HELP.as_str()
)]
struct Cli {
    /// Report drift and change nothing; exit 1 when anything is stale
    #[arg(long)]
    check: bool,

    /// Machine-readable output (alias for --format json)
    #[arg(long)]
    json: bool,

    /// Output format
    #[arg(long, value_enum)]
    format: Option<Format>,
}

/// What happened to one skill directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    InSync,
    /// `--check`: listed, but not vendored.
    Missing,
    /// `--check`: vendored, but not what the pinned rev carries.
    Drifted,
    /// `--check`: vendored, but no longer listed.
    Orphan,
    Added,
    Updated,
    Pruned,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Self::InSync => "in sync",
            Self::Missing => "missing",
            Self::Drifted => "drifted",
            Self::Orphan => "orphan",
            Self::Added => "added",
            Self::Updated => "updated",
            Self::Pruned => "pruned",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
struct Row {
    skill: String,
    action: Action,
}

/// The `--json` envelope (CLI Standard §6).
#[derive(Debug, Serialize)]
struct Envelope<'a> {
    metadata: Metadata,
    data: Data<'a>,
}

#[derive(Debug, Serialize)]
struct Metadata {
    tool: &'static str,
    version: &'static str,
    command: String,
    /// ISO 8601 UTC, `Z`-suffixed (Standard §14.2).
    timestamp: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    dry_run: bool,
    maintainer: &'static str,
    website: &'static str,
}

#[derive(Debug, Serialize)]
struct Data<'a> {
    check: bool,
    /// The full `construct` revision from flake.lock.
    construct_rev: &'a str,
    /// `.github/skills/` matches that revision (after this run's rewrite,
    /// when not `--check`).
    in_sync: bool,
    results: &'a [Row],
}

/// ISO 8601 UTC, second precision, `Z`-suffixed.
fn now_utc() -> String {
    let now = jiff::Timestamp::now();
    now.round(jiff::Unit::Second).unwrap_or(now).to_string()
}

/// The command line as run, for `metadata.command` and errors.
fn command_line() -> String {
    std::env::args().collect::<Vec<_>>().join(" ")
}

/// Exit codes, as `describe` lists them.
mod exit {
    pub const DRIFT: u8 = 1;
    pub const NO_CHECKOUT: u8 = 3;
    pub const FAILED: u8 = 4;
}

/// A structured error (CLI Standard §8): one JSON object on stderr with
/// `--json`, an `[ERROR]` line and a hint otherwise.
fn fail(json: bool, code: &str, exit: u8, message: &str, hint: &str) -> ExitCode {
    if json {
        let err = serde_json::json!({
            "error": {
                "code": code,
                "exit_code": exit,
                "message": message,
                "hint": hint,
                "timestamp": now_utc(),
                "command": command_line(),
                "docs_url": OS_URL,
            }
        });
        eprintln!("{err}");
    } else {
        eprintln!("[ERROR] {message}");
        eprintln!("  hint: {hint}");
    }
    ExitCode::from(exit)
}

/// `describe`: the flag, skill and exit-code surface.
fn describe() -> serde_json::Value {
    serde_json::json!({
        "command": "sync-skills",
        "usage": "sync-skills [--check] [--json | --format human|json]",
        "vendor_dir": VENDOR_DIR,
        "skills": SKILLS,
        "flags": {
            "--check": "report drift; change nothing; exit 1 when anything is stale",
            "--json": "the metadata + data envelope on stdout; `schema` gives its JSON Schema",
        },
        "actions": {
            "check": ["in_sync", "missing", "drifted", "orphan"],
            "sync": ["in_sync", "added", "updated", "pruned"],
        },
        "exit_codes": {
            "0": "in sync, or rewritten",
            "1": "--check found drift",
            "2": "usage error",
            "3": "not inside a Bravais checkout",
            "4": "failed: unreadable lock, fetch error, a listed skill missing upstream, or an I/O error",
        },
    })
}

/// `schema`: JSON Schema of the `--json` output.
fn schema() -> serde_json::Value {
    let string = serde_json::json!({ "type": "string" });
    serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "sync-skills --json",
        "type": "object",
        "required": ["metadata", "data"],
        "properties": {
            "metadata": {
                "type": "object",
                "required": ["tool", "version", "command", "timestamp", "maintainer", "website"],
                "properties": {
                    "tool": string, "version": string, "command": string,
                    "timestamp": { "type": "string", "format": "date-time" },
                    "dry_run": { "type": "boolean" },
                    "maintainer": string, "website": string,
                },
            },
            "data": {
                "type": "object",
                "required": ["check", "construct_rev", "in_sync", "results"],
                "properties": {
                    "check": { "type": "boolean" },
                    "construct_rev": string,
                    "in_sync": { "type": "boolean" },
                    "results": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["skill", "action"],
                            "properties": {
                                "skill": string,
                                "action": { "enum": ["in_sync", "missing", "drifted", "orphan", "added", "updated", "pruned"] },
                            },
                        },
                    },
                },
            },
        },
    })
}

/// `schema` or `describe` as the first word that is not a flag, so
/// `--json schema` works as well as `schema`.
fn introspection(args: &[String]) -> Option<serde_json::Value> {
    match args
        .iter()
        .skip(1)
        .find(|a| !a.starts_with('-'))
        .map(String::as_str)
    {
        Some("schema") => Some(schema()),
        Some("describe") => Some(describe()),
        _ => None,
    }
}

/// Move to the top of the Bravais checkout the working directory is in.
fn enter_checkout() -> Result<(), String> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .stderr(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("git could not run: {e}"))?;
    if !out.status.success() {
        return Err("not inside a git checkout".to_owned());
    }
    let root = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    std::env::set_current_dir(&root).map_err(|e| format!("cannot enter {root}: {e}"))?;
    if !Path::new(SENTINEL).is_file() {
        return Err(format!("{root} is not a Bravais checkout (no {SENTINEL})"));
    }
    Ok(())
}

/// The directory names under `dir` (none when it does not exist).
fn vendored(dir: &Path) -> std::io::Result<Vec<String>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut v = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            v.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    v.sort_unstable();
    Ok(v)
}

/// Compare (and unless `check`, rewrite) every listed skill against the
/// upstream tree at `src`, then deal with orphans: directories vendored but
/// no longer listed, a skill renamed or removed upstream. Leaving orphans
/// behind is how `rust-guidelines` and `spacecraft-standard` outlived their
/// upstream names for months.
fn sync(src: &Path, vendor: &Path, check: bool) -> Result<Vec<Row>, String> {
    // Every listed skill must exist upstream before anything is touched, so
    // a bad list never leaves a half-rewritten tree.
    let absent: Vec<&str> = SKILLS
        .iter()
        .copied()
        .filter(|s| !src.join(s).is_dir())
        .collect();
    if !absent.is_empty() {
        return Err(format!(
            "not in Construct at the pinned rev: {}. Renamed or removed upstream; fix SKILLS in pkgs/sync-skills/src/main.rs",
            absent.join(", ")
        ));
    }
    let io = |what: &str, p: &Path, e: std::io::Error| format!("{what} {}: {e}", p.display());

    let existing = vendored(vendor).map_err(|e| io("cannot list", vendor, e))?;
    if !check {
        std::fs::create_dir_all(vendor).map_err(|e| io("cannot create", vendor, e))?;
    }

    let mut rows = Vec::with_capacity(SKILLS.len());
    for skill in SKILLS {
        let (up, dest) = (src.join(skill), vendor.join(skill));
        // Only "not found" means missing; anything else (a permission error)
        // is a failure, not drift.
        let absent = match std::fs::symlink_metadata(&dest) {
            Ok(_) => false,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
            Err(e) => return Err(io("cannot read", &dest, e)),
        };
        let action = if absent {
            if check {
                Action::Missing
            } else {
                Action::Added
            }
        } else if tree::same(&dest, &up).map_err(|e| io("cannot compare", &dest, e))? {
            Action::InSync
        } else if check {
            Action::Drifted
        } else {
            Action::Updated
        };
        if matches!(action, Action::Added | Action::Updated) {
            tree::remove(&dest).map_err(|e| io("cannot remove", &dest, e))?;
            tree::copy(&up, &dest).map_err(|e| io("cannot copy into", &dest, e))?;
        }
        rows.push(Row {
            skill: (*skill).to_owned(),
            action,
        });
    }
    for orphan in existing.iter().filter(|v| !SKILLS.contains(&v.as_str())) {
        if !check {
            let p = vendor.join(orphan);
            tree::remove(&p).map_err(|e| io("cannot remove", &p, e))?;
        }
        rows.push(Row {
            skill: orphan.clone(),
            action: if check {
                Action::Orphan
            } else {
                Action::Pruned
            },
        });
    }
    Ok(rows)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if let Some(v) = introspection(&args) {
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return ExitCode::SUCCESS;
    }
    let cli = Cli::parse();
    let json = cli.json || cli.format == Some(Format::Json);

    if let Err(why) = enter_checkout() {
        return fail(
            json,
            "NO_CHECKOUT",
            exit::NO_CHECKOUT,
            &why,
            "cd into the Bravais checkout, then `nix run .#sync-skills`",
        );
    }

    let pin = match std::fs::read_to_string(LOCK_FILE)
        .map_err(|e| format!("cannot read {LOCK_FILE}: {e}"))
        .and_then(|t| Pin::from_lock(&t))
    {
        Ok(p) => p,
        Err(why) => {
            return fail(
                json,
                "BAD_LOCK",
                exit::FAILED,
                &why,
                "flake.lock must pin `construct` as a github input",
            )
        }
    };
    eprintln!("construct pinned at {} ({LOCK_FILE})", pin.short());

    let src = match pin.fetch() {
        Ok(s) => s,
        Err(why) => {
            return fail(
                json,
                "FETCH_FAILED",
                exit::FAILED,
                &why,
                "check the network; set GITHUB_TOKEN (or NIX_CONFIG access-tokens) if GitHub rate-limits",
            )
        }
    };

    let rows = match sync(Path::new(&src), Path::new(VENDOR_DIR), cli.check) {
        Ok(r) => r,
        Err(why) => {
            return fail(
                json,
                "SYNC_FAILED",
                exit::FAILED,
                &why,
                "nothing was changed when a listed skill is missing upstream; otherwise review `git status .github/skills/`",
            )
        }
    };
    let stale = rows.iter().any(|r| r.action != Action::InSync);
    // A rewrite leaves the tree in sync; only --check can end stale.
    let in_sync = !(cli.check && stale);

    if json {
        let env = Envelope {
            metadata: Metadata {
                tool: env!("CARGO_PKG_NAME"),
                version: env!("CARGO_PKG_VERSION"),
                command: command_line(),
                timestamp: now_utc(),
                dry_run: cli.check,
                maintainer: MAINTAINER,
                website: OS_URL,
            },
            data: Data {
                check: cli.check,
                construct_rev: &pin.rev,
                in_sync,
                results: &rows,
            },
        };
        println!("{}", serde_json::to_string_pretty(&env).unwrap_or_default());
    } else {
        print_table(&rows);
        println!();
        if !stale {
            println!("{VENDOR_DIR} matches Construct {}", pin.short());
        } else if cli.check {
            println!("{VENDOR_DIR} is stale: run `nix run .#sync-skills` and commit the result");
        } else {
            println!(
                "{VENDOR_DIR} rewritten to Construct {}: review with `git diff --stat {VENDOR_DIR}/` and commit",
                pin.short()
            );
        }
    }
    if in_sync {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(exit::DRIFT)
    }
}

/// One row per skill. Columns are separated by `│`, which Preflight's TUI
/// recognizes as a table row and pans sideways instead of wrapping.
fn print_table(rows: &[Row]) {
    let w = rows
        .iter()
        .map(|r| r.skill.chars().count())
        .chain(["skill".len()])
        .max()
        .unwrap_or(0);
    println!("{:<w$} │ action", "skill");
    for r in rows {
        println!("{:<w$} │ {}", r.skill, r.action.label());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sync-skills-main-{}-{name}", std::process::id()));
        let _ = tree::remove(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// An upstream tree carrying every listed skill.
    fn upstream(root: &Path) {
        for s in SKILLS {
            fs::create_dir_all(root.join(s)).unwrap();
            fs::write(root.join(s).join("SKILL.md"), format!("name: {s}\n")).unwrap();
        }
        fs::create_dir_all(root.join("not-vendored")).unwrap();
    }

    fn actions(rows: &[Row], a: Action) -> Vec<&str> {
        rows.iter()
            .filter(|r| r.action == a)
            .map(|r| r.skill.as_str())
            .collect()
    }

    #[test]
    fn check_reports_then_sync_repairs() {
        let d = scratch("cycle");
        let (src, vendor) = (d.join("src"), d.join("vendor"));
        upstream(&src);

        // Nothing vendored yet: every skill missing, nothing written.
        let rows = sync(&src, &vendor, true).unwrap();
        assert_eq!(actions(&rows, Action::Missing).len(), SKILLS.len());
        assert!(!vendor.exists());

        // A rewrite adds them all and the next check is clean.
        let rows = sync(&src, &vendor, false).unwrap();
        assert_eq!(actions(&rows, Action::Added).len(), SKILLS.len());
        let rows = sync(&src, &vendor, true).unwrap();
        assert!(rows.iter().all(|r| r.action == Action::InSync));

        // A hand edit and a stray directory: drift and an orphan.
        fs::write(vendor.join(SKILLS[0]).join("SKILL.md"), "edited\n").unwrap();
        fs::create_dir_all(vendor.join("rust-guidelines")).unwrap();
        let rows = sync(&src, &vendor, true).unwrap();
        assert_eq!(actions(&rows, Action::Drifted), [SKILLS[0]]);
        assert_eq!(actions(&rows, Action::Orphan), ["rust-guidelines"]);

        let rows = sync(&src, &vendor, false).unwrap();
        assert_eq!(actions(&rows, Action::Updated), [SKILLS[0]]);
        assert_eq!(actions(&rows, Action::Pruned), ["rust-guidelines"]);
        assert!(!vendor.join("rust-guidelines").exists());
        assert!(!vendor.join("not-vendored").exists());
        assert!(sync(&src, &vendor, true)
            .unwrap()
            .iter()
            .all(|r| r.action == Action::InSync));
        tree::remove(&d).unwrap();
    }

    #[test]
    fn a_skill_missing_upstream_changes_nothing() {
        let d = scratch("absent");
        let (src, vendor) = (d.join("src"), d.join("vendor"));
        upstream(&src);
        sync(&src, &vendor, false).unwrap();
        fs::write(vendor.join(SKILLS[0]).join("SKILL.md"), "edited\n").unwrap();
        tree::remove(&src.join(SKILLS[1])).unwrap();

        let err = sync(&src, &vendor, false).unwrap_err();
        assert!(err.contains(SKILLS[1]));
        assert_eq!(
            fs::read_to_string(vendor.join(SKILLS[0]).join("SKILL.md")).unwrap(),
            "edited\n"
        );
        tree::remove(&d).unwrap();
    }

    #[test]
    fn an_unreadable_destination_is_an_error_not_drift() {
        let d = scratch("unreadable");
        let src = d.join("src");
        upstream(&src);
        // A NUL is refused by the OS layer for any user, root included,
        // unlike a permission bit.
        let vendor = d.join("ven\0dor");
        let err = sync(&src, &vendor, true).unwrap_err();
        assert!(err.contains("cannot read"), "{err}");
        tree::remove(&d).unwrap();
    }

    #[test]
    fn introspection_is_found_after_flags() {
        let args = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(introspection(&args(&["s", "--json", "schema"])).unwrap()["$schema"].is_string());
        assert!(introspection(&args(&["s", "describe"])).unwrap()["exit_codes"].is_object());
        assert!(introspection(&args(&["s", "--check"])).is_none());
    }

    #[test]
    fn the_skill_list_is_sorted_and_unique() {
        let mut sorted = SKILLS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted, SKILLS);
    }

    #[test]
    fn overflow_checks_are_on() {
        let wrapped =
            std::panic::catch_unwind(|| std::hint::black_box(u8::MAX) + std::hint::black_box(1u8));
        assert!(
            wrapped.is_err(),
            "overflow checks are off in this build (Standard §3.2.2)"
        );
    }
}
