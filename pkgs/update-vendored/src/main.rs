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
// Progress goes to stderr; the summary (a table, or one JSON envelope with
// `--json`) to stdout. The exit status is 0 even when packages fail: Preflight
// and the monthly `--check` reminder read the result, not the status. It is
// non-zero only for a usage error (2) or when no checkout is found (1).

mod io;
mod text;
mod updaters;

use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use serde::Serialize;

use updaters::{Mode, Row, PACKAGES};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    Human,
    Json,
}

/// Bump the vendored upstream packages that `nix flake update` cannot move.
#[derive(Debug, Parser)]
#[command(name = "update-vendored", version)]
struct Cli {
    /// One package to update (default: all). `schema` or `describe` print the
    /// machine-readable flag and exit-code surface instead.
    package: Option<String>,

    /// Report only; change nothing
    #[arg(long)]
    check: bool,

    /// Leave a bump whose build fails in the tree, to fix its packaging by hand
    #[arg(long)]
    keep_failed: bool,

    /// Machine-readable output (alias for --format json)
    #[arg(long)]
    json: bool,

    /// Output format
    #[arg(long, value_enum)]
    format: Option<Format>,
}

/// The `--json` envelope.
#[derive(Debug, Serialize)]
struct Envelope<'a> {
    command: &'static str,
    check: bool,
    results: &'a [Row],
    /// Pin files this run left modified (after reverts).
    changed_files: Vec<&'a str>,
}

fn schema() -> serde_json::Value {
    serde_json::json!({
        "command": "update-vendored",
        "usage": "update-vendored [PACKAGE] [--check] [--keep-failed] [--json | --format human|json]",
        "packages": PACKAGES,
        "flags": {
            "--check": "report only; change nothing",
            "--keep-failed": "leave a bump whose build fails in the tree (default: revert it)",
            "--json": "one JSON envelope on stdout: {command, check, results: [{package, current, latest, action, file}], changed_files}",
        },
        "actions": ["up to date", "update available", "updated", "build failed (reverted)", "build failed", "error: …"],
        "exit_codes": {
            "0": "ran (packages may still have failed: read `results`)",
            "1": "no git checkout found",
            "2": "usage error (unknown package or flag)",
        },
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if matches!(args.get(1).map(String::as_str), Some("schema" | "describe")) {
        println!("{}", serde_json::to_string_pretty(&schema()).unwrap_or_default());
        return ExitCode::SUCCESS;
    }
    let cli = Cli::parse();
    let json = cli.json || cli.format == Some(Format::Json);
    install_tls_provider();

    let targets: Vec<&str> = match cli.package.as_deref() {
        None => PACKAGES.to_vec(),
        Some(p) if PACKAGES.contains(&p) => vec![p],
        Some(p) => {
            eprintln!(
                "error: unknown package '{p}' — one of: {}",
                PACKAGES.join(", ")
            );
            return ExitCode::from(2);
        }
    };

    let Ok(root) = std::process::Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
    else {
        eprintln!("error: git not found");
        return ExitCode::from(1);
    };
    let root = String::from_utf8_lossy(&root.stdout).trim().to_owned();
    if root.is_empty() || std::env::set_current_dir(&root).is_err() {
        eprintln!("error: run inside the Bravais checkout");
        return ExitCode::from(1);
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
            command: "update-vendored",
            check: cli.check,
            results: &results,
            changed_files: changed,
        };
        println!("{}", serde_json::to_string_pretty(&env).unwrap_or_default());
    } else {
        print_table(&results, cli.keep_failed);
    }
    ExitCode::SUCCESS
}

/// ureq is built without a crypto provider (Cargo.toml): install ring.
/// rustls deprecates ring's provider for lacking post-quantum key exchange,
/// which guards long-lived secrets; these requests fetch public release
/// metadata, so that does not apply, and aws-lc-rs does not build here.
#[expect(deprecated, reason = "ring has no post-quantum key exchange; public metadata only")]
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
        .map(|r| [cell(&r.package), cell(&r.current), cell(&r.latest), cell(&r.action)])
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
    fn the_envelope_names_changed_files_and_results() {
        let rows = vec![];
        let env = Envelope {
            command: "update-vendored",
            check: true,
            results: &rows,
            changed_files: vec!["pkgs/x/package.nix"],
        };
        let v = serde_json::to_value(&env).unwrap();
        assert_eq!(v["command"], "update-vendored");
        assert_eq!(v["changed_files"][0], "pkgs/x/package.nix");
        assert!(v["results"].is_array());
    }

    #[test]
    fn the_schema_lists_every_package() {
        assert_eq!(schema()["packages"].as_array().unwrap().len(), PACKAGES.len());
    }
}
