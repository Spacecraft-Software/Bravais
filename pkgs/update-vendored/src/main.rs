// SPDX-License-Identifier: GPL-3.0-or-later
//
// update-vendored: bump the version+hash-pinned upstream packages that
// `nix flake update` cannot move (AGENTS.md "Vendored upstream binaries").
//
// Each package's upstream source of truth is read, compared with its pin, and
// — unless `--check` — the pin is rewritten in place and the package built. A
// bump whose build fails is reverted (`--keep-failed` keeps it to fix by
// hand). Rewrites are textual and idempotent: review with `git diff`.
//
// Run it from the checkout it edits, `nix run .#update-vendored -- …`, so the
// updater and the pin files never come from different revisions.
//
// Progress goes to stderr; the summary (a table, or the CLI Standard's
// `metadata` + `data` envelope with `--json`) to stdout. The exit status is 0
// even when packages fail: Preflight and the monthly `--check` reminder read
// the result, not the status. `--strict` (Preflight passes it) exits 1 when a
// package failed. Otherwise it is non-zero only for a usage error (2) or
// when no Bravais checkout is found (1); those print a structured error on
// stderr (`--json`) or an `[ERROR]` line.

mod io;
mod text;
mod updaters;

use std::process::ExitCode;
use std::sync::LazyLock;

use clap::{Parser, ValueEnum};
use serde::Serialize;

use io::{OS_NAME, OS_URL};
use updaters::{Mode, Row, PACKAGES};

const MAINTAINER: &str = "Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

/// A file only a Bravais checkout carries: `git rev-parse` finds any
/// repository, and the updaters must not run against someone else's.
const SENTINEL: &str = "pkgs/update-vendored/Cargo.toml";

// §15.2: --version carries the maintainer and the project URL. clap's bare
// `version` prints name and number only, so the attribution goes in
// long_version, which both -V and --version render. Built at run time because
// the OS name and URL come from option_env! with fallbacks (src/io.rs).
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
         \x20 nix run .#update-vendored                    Bump every pin, build each, revert failures\n\
         \x20 nix run .#update-vendored -- --check         Report what is behind; change nothing\n\
         \x20 nix run .#update-vendored -- ollama          One package\n\
         \x20 nix run .#update-vendored -- --check --json  The standard envelope on stdout\n\
         \x20 nix run .#update-vendored -- describe        Flags, packages and exit codes as JSON\n\
         \n\
         Run it from the {OS_NAME} checkout it edits. GITHUB_TOKEN, when set, is\n\
         used for the GitHub API and handed to nix (`preflight --update-vendored`\n\
         passes `gh auth token`).\n\
         \n\
         Maintained by {MAINTAINER}\n{OS_URL}"
    )
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    Human,
    Json,
}

/// Bump the vendored upstream packages that `nix flake update` cannot move.
#[derive(Debug, Parser)]
#[command(
    name = "update-vendored",
    version,
    long_version = LONG_VERSION.as_str(),
    after_help = AFTER_HELP.as_str()
)]
struct Cli {
    /// One package to update (default: all). `schema` prints the JSON Schema
    /// of the `--json` output; `describe` the flags, packages and exit codes.
    package: Option<String>,

    /// Report only; change nothing
    #[arg(long)]
    check: bool,

    /// Leave a bump whose build fails in the tree, to fix its packaging by hand
    #[arg(long)]
    keep_failed: bool,

    /// Exit 1 when any package could not be checked or built
    #[arg(long)]
    strict: bool,

    /// Machine-readable output (alias for --format json)
    #[arg(long)]
    json: bool,

    /// Output format
    #[arg(long, value_enum)]
    format: Option<Format>,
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

impl Metadata {
    fn new(command: String, dry_run: bool) -> Self {
        Self {
            tool: env!("CARGO_PKG_NAME"),
            version: env!("CARGO_PKG_VERSION"),
            command,
            timestamp: now_utc(),
            dry_run,
            maintainer: MAINTAINER,
            website: OS_URL,
        }
    }
}

#[derive(Debug, Serialize)]
struct Data<'a> {
    check: bool,
    results: &'a [Row],
    /// Pin files this run left modified (after reverts).
    changed_files: Vec<&'a str>,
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

/// A structured error (CLI Standard §8): one JSON object on stderr with
/// `--json`, an `[ERROR]` line and a hint otherwise. Returns the exit code.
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

/// `describe`: the flag, package and exit-code surface.
fn describe() -> serde_json::Value {
    serde_json::json!({
        "command": "update-vendored",
        "usage": "update-vendored [PACKAGE] [--check] [--keep-failed] [--strict] [--json | --format human|json]",
        "packages": PACKAGES,
        "flags": {
            "--check": "report only; change nothing",
            "--keep-failed": "leave a bump whose build fails in the tree (default: revert it)",
            "--strict": "exit 1 when any package could not be checked or built",
            "--json": "the metadata + data envelope on stdout; `schema` gives its JSON Schema",
        },
        "env": {
            "GITHUB_TOKEN": "authenticates GitHub API calls and is passed to nix as extra-access-tokens",
        },
        "actions": ["up to date", "update available", "updated", "build failed (reverted)", "build failed", "error: …"],
        "exit_codes": {
            "0": "ran (without --strict, packages may still have failed: read data.results)",
            "1": "not inside a Bravais checkout; with --strict, a package failed",
            "2": "usage error (unknown package or flag)",
        },
    })
}

/// `schema`: JSON Schema of the `--json` output.
fn schema() -> serde_json::Value {
    let string = serde_json::json!({ "type": "string" });
    serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "update-vendored --json",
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
                "required": ["check", "results", "changed_files"],
                "properties": {
                    "check": { "type": "boolean" },
                    "results": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["package", "current", "latest", "action", "file"],
                            "properties": {
                                "package": { "enum": PACKAGES },
                                "current": string, "latest": string,
                                "action": string, "file": string,
                            },
                        },
                    },
                    "changed_files": { "type": "array", "items": string },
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
    if !std::path::Path::new(SENTINEL).is_file() {
        return Err(format!("{root} is not a Bravais checkout (no {SENTINEL})"));
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if let Some(v) = introspection(&args) {
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return ExitCode::SUCCESS;
    }
    let cli = Cli::parse();
    let json = cli.json || cli.format == Some(Format::Json);
    install_tls_provider();

    let targets: Vec<&str> = match cli.package.as_deref() {
        None => PACKAGES.to_vec(),
        Some(p) if PACKAGES.contains(&p) => vec![p],
        Some(p) => {
            return fail(
                json,
                "UNKNOWN_PACKAGE",
                2,
                &format!("unknown package '{p}'"),
                &format!("one of: {}", PACKAGES.join(", ")),
            );
        }
    };

    if let Err(why) = enter_checkout() {
        return fail(
            json,
            "NO_CHECKOUT",
            1,
            &why,
            "cd into the Bravais checkout, then `nix run .#update-vendored -- …`",
        );
    }

    let mode = Mode {
        check: cli.check,
        keep_failed: cli.keep_failed,
    };
    // Each package is isolated: ANY failure — an upstream 404, a moved
    // release asset, a prefetch timeout, a broken build — costs that one
    // package, never the ones after it.
    let total = targets.len();
    let results: Vec<Row> = targets
        .iter()
        .enumerate()
        .map(|(i, p)| {
            eprintln!("[{}/{total}] checking {p} …", i + 1);
            updaters::run(p, mode).unwrap_or_else(|e| Row::error(p, &e))
        })
        .collect();

    let mut changed: Vec<&str> = results
        .iter()
        .filter(|r| r.changed)
        .map(|r| r.file.as_str())
        .collect();
    changed.sort_unstable();
    changed.dedup();

    if json {
        let env = Envelope {
            metadata: Metadata::new(command_line(), cli.check),
            data: Data {
                check: cli.check,
                results: &results,
                changed_files: changed,
            },
        };
        println!("{}", serde_json::to_string_pretty(&env).unwrap_or_default());
    } else {
        print_table(&results, cli.keep_failed);
    }
    if cli.strict && results.iter().any(Row::needs_attention) {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// ureq is built without a crypto provider (Cargo.toml): install ring.
/// rustls deprecates ring's provider for lacking post-quantum key exchange,
/// which guards long-lived secrets; these requests fetch public release
/// metadata, so that does not apply, and aws-lc-rs does not build here.
#[expect(
    deprecated,
    reason = "ring has no post-quantum key exchange; public metadata only"
)]
fn install_tls_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// The human summary: one row per package, then the ones needing attention.
/// Columns are separated by `│`, which Preflight's TUI recognises as a table
/// row and pans sideways instead of wrapping.
fn print_table(rows: &[Row], keep_failed: bool) {
    let cell = |s: &str| s.replace('\n', ", ");
    let headers = ["package", "current", "latest", "action"];
    let table: Vec<[String; 4]> = rows
        .iter()
        .map(|r| {
            [
                cell(&r.package),
                cell(&r.current),
                cell(&r.latest),
                cell(&r.action),
            ]
        })
        .collect();
    let width = |i: usize| {
        table
            .iter()
            .map(|r| r[i].chars().count())
            .chain([headers[i].len()])
            .max()
            .unwrap_or(0)
    };
    let widths = [width(0), width(1), width(2)];
    let line = |c: [&str; 4]| {
        println!(
            "{:<w0$} │ {:<w1$} │ {:<w2$} │ {}",
            c[0],
            c[1],
            c[2],
            c[3],
            w0 = widths[0],
            w1 = widths[1],
            w2 = widths[2]
        );
    };
    line(headers);
    for r in &table {
        line([&r[0], &r[1], &r[2], &r[3]]);
    }
    let failed: Vec<&Row> = rows.iter().filter(|r| r.needs_attention()).collect();
    if !failed.is_empty() {
        println!();
        println!(
            "{} of {} package(s) need attention:",
            failed.len(),
            rows.len()
        );
        for f in &failed {
            println!("  {}: {}", f.package, f.action);
        }
        if keep_failed {
            println!("Files may already carry the new version/hash — review with `git diff`.");
        } else {
            println!("Failed bumps were reverted; re-run with --keep-failed to work on one.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_envelope_carries_metadata_and_data() {
        let rows = vec![];
        let env = Envelope {
            metadata: Metadata::new("update-vendored --check --json".into(), true),
            data: Data {
                check: true,
                results: &rows,
                changed_files: vec!["pkgs/x/package.nix"],
            },
        };
        let v = serde_json::to_value(&env).unwrap();
        assert_eq!(v["metadata"]["tool"], "update-vendored");
        assert_eq!(v["metadata"]["dry_run"], true);
        assert!(v["metadata"]["timestamp"].as_str().unwrap().ends_with('Z'));
        assert_eq!(v["data"]["changed_files"][0], "pkgs/x/package.nix");
        assert!(v["data"]["results"].is_array());
    }

    #[test]
    fn introspection_is_found_after_flags() {
        let args = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(introspection(&args(&["uv", "--json", "schema"])).unwrap()["$schema"].is_string());
        assert!(introspection(&args(&["uv", "describe"])).unwrap()["exit_codes"].is_object());
        assert!(introspection(&args(&["uv", "--check", "ollama"])).is_none());
    }

    #[test]
    fn describe_lists_every_package() {
        assert_eq!(
            describe()["packages"].as_array().unwrap().len(),
            PACKAGES.len()
        );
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
