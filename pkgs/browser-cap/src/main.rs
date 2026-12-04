// SPDX-License-Identifier: GPL-3.0-or-later
//
// browser-cap — lift or restore the memory cap on web browsers.
//
// modules/core/memory.nix runs every Flatpak browser in app-browsers.slice,
// capped at a share of RAM and swap, so a runaway tab costs one tab instead of
// starving the session. Sometimes the cap is in the way (a heavy web app, a
// browser-based IDE); this lifts it until the next login and puts it back.
//
//   browser-cap status   the limits in force, what Bravais configured, usage
//   browser-cap off      `systemctl --user set-property --runtime … =infinity`
//   browser-cap on       remove those overrides, `systemctl --user daemon-reload`
//
// Both changes are the user manager's own, so nothing here needs root, and
// both are idempotent: lifting a lifted cap or restoring a capped one is a
// success (CLI Standard rule 3).
//
// Standard §3.1: no `unwrap`/`expect` on any fallible runtime path; every
// failure of `systemctl` becomes a structured error with a hint.

mod output;
mod slice;

use std::fmt::Write as _;

use clap::{Parser, Subcommand};

use output::{AppError, ColorWhen, Exit, Format, Level, Out};
use slice::{State, Status};

#[derive(Parser, Debug)]
#[command(
    name = "browser-cap",
    version,
    // §15.2: --version carries the maintainer and the project URL.
    long_version = concat!(
        env!("CARGO_PKG_VERSION"), "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        "GPL-3.0-or-later\n",
        "https://Bravais.SpacecraftSoftware.org/"
    ),
    about = "Lift or restore the memory cap on web browsers (app-browsers.slice).",
    after_help = concat!(
        "EXAMPLES:\n",
        "  browser-cap status             Limits in force, Bravais's configured cap, usage\n",
        "  browser-cap status --json      The same, machine-readable\n",
        "  browser-cap off                Lift the cap until you log out\n",
        "  browser-cap off --dry-run      Show the systemctl call without making it\n",
        "  browser-cap on                 Put the configured cap back now\n",
        "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        "https://Bravais.SpacecraftSoftware.org/"
    )
)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "this IS the flag surface; enums here would only rename the same independent switches"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,

    /// Emit machine-readable JSON (alias for --format json)
    #[arg(long, global = true)]
    json: bool,

    /// Output format
    #[arg(long, global = true, value_enum)]
    format: Option<Format>,

    /// Colour policy
    #[arg(long, global = true, value_enum, default_value = "auto")]
    color: ColorWhen,

    /// Disable colour (equivalent to --color never)
    #[arg(long, global = true)]
    no_color: bool,

    /// Lower the severity floor to info (shows what systemctl said)
    #[arg(long, short, global = true, conflicts_with = "quiet")]
    verbose: bool,

    /// Raise the severity floor to errors only
    #[arg(long, short, global = true)]
    quiet: bool,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// The limits in force, the configured cap, and what the browsers use
    Status,
    /// Lift the cap until you log out (or until `browser-cap on`)
    Off {
        /// Print the systemctl call and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Restore the configured cap now
    On {
        /// Print the systemctl call and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Emit the JSON Schema of the command surface
    Schema,
    /// Emit a compact capability manifest
    Describe,
}

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();

    let color = if cli.no_color {
        ColorWhen::Never
    } else {
        cli.color
    };
    let format = if cli.json {
        Some(Format::Json)
    } else {
        cli.format
    };
    let out = Out::resolve(format, color, cli.verbose, cli.quiet);

    let code = match cli.command {
        Cmd::Status => cmd_status(out),
        Cmd::Off { dry_run } => cmd_change(out, Change::Lift, dry_run),
        Cmd::On { dry_run } => cmd_change(out, Change::Restore, dry_run),
        Cmd::Schema => cmd_schema(out),
        Cmd::Describe => cmd_describe(out),
    };

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "exit codes are 0..=125 by construction; the enum has no other values"
    )]
    std::process::ExitCode::from(code as u8)
}

/// The state as text for a human, one `label  value` row per line.
fn render(st: &Status) -> String {
    let mut h = String::new();
    let _ = writeln!(h, "  state       {}", st.state.as_str());
    let l = &st.limits;
    if l.memory_high.is_none() && l.memory_max.is_none() && l.memory_swap_max.is_none() {
        h.push_str("  limits      none\n");
    } else {
        let _ = writeln!(
            h,
            "  limits      high {}, max {}, swap {}",
            slice::human_bytes(l.memory_high),
            slice::human_bytes(l.memory_max),
            slice::human_bytes(l.memory_swap_max)
        );
    }
    if let Some(c) = &st.configured {
        let show = |v: &Option<String>| v.clone().unwrap_or_else(|| "none".to_owned());
        let _ = writeln!(
            h,
            "  configured  high {} of RAM, max {} of RAM, swap {} of RAM",
            show(&c.memory_high),
            show(&c.memory_max),
            show(&c.memory_swap_max)
        );
    }
    if st.memory_current.is_none() {
        h.push_str("  in use      no browser running\n");
    } else {
        let _ = writeln!(
            h,
            "  in use      {} RAM, {} swap",
            slice::human_bytes(st.memory_current),
            slice::human_bytes(st.swap_current.or(Some(0)))
        );
    }
    for p in &st.override_paths {
        let _ = writeln!(h, "  override    {p}");
    }
    h
}

/// The error for a `systemctl` that failed or could not start.
fn systemctl_error(out: Out, e: &slice::Error, command: &str) -> i32 {
    if let slice::Error::Remove(path, _) = e {
        return out.fail(
            &AppError::new("REMOVE_FAILED", Exit::Failure, e.to_string(), command)
                .with_hint(format!("rm {path} && systemctl --user daemon-reload")),
        );
    }
    let hint = match e {
        slice::Error::Spawn(_) => {
            "systemctl comes with systemd; run this on Steelbore OS, in your own session"
        }
        slice::Error::Failed(_) | slice::Error::Remove(..) => {
            "run it in your own desktop session: it talks to your user manager \
             (`systemctl --user status` should work there)"
        }
    };
    out.fail(
        &AppError::new("SYSTEMCTL_FAILED", Exit::Failure, e.to_string(), command).with_hint(hint),
    )
}

fn cmd_status(out: Out) -> i32 {
    let st = match slice::status() {
        Ok(st) => st,
        Err(e) => return systemctl_error(out, &e, "browser-cap status"),
    };
    match st.state {
        State::NotConfigured => out.say(
            Level::Warn,
            "app-browsers.slice has no unit file: the cap arrives with the next rebuild",
        ),
        State::Lifted if st.override_persistent => out.say(
            Level::Warn,
            "the cap is lifted by a saved override that survives logout; `browser-cap on` removes it",
        ),
        State::Lifted => out.say(
            Level::Info,
            "the cap is lifted until you log out; `browser-cap on` restores it now",
        ),
        State::Capped => {}
    }
    out.emit("browser-cap status", &st, false, &render(&st));
    Exit::Success as i32
}

#[derive(Debug, Clone, Copy)]
enum Change {
    Lift,
    Restore,
}

/// The plan a `--dry-run` reports.
#[derive(Debug, serde::Serialize)]
struct Plan {
    from: State,
    to: State,
    /// The override files `on` removes (only the cap's own); empty for `off`.
    remove: Vec<String>,
    /// The `systemctl` call; empty when nothing needs to run.
    argv: Vec<String>,
}

fn cmd_change(out: Out, change: Change, dry_run: bool) -> i32 {
    let command = match change {
        Change::Lift => "browser-cap off",
        Change::Restore => "browser-cap on",
    };
    let before = match slice::status() {
        Ok(st) => st,
        Err(e) => return systemctl_error(out, &e, command),
    };

    // Without the unit there is nothing to lift, and a "restore" would leave
    // nothing capped: both are a missing resource, not a success.
    if before.state == State::NotConfigured {
        return out.fail(
            &AppError::new(
                "NOT_CONFIGURED",
                Exit::NotFound,
                "app-browsers.slice has no unit file, so there is no browser cap here",
                command,
            )
            .with_hint("rebuild (`rebuild`) to install the cap from modules/core/memory.nix"),
        );
    }

    // Restoring a cap that is in force does nothing: there is no override to
    // remove. Lifting always runs; setting infinity twice is harmless and
    // keeps the result independent of what the check saw. Restoring removes
    // only the cap's own overrides (`slice::is_cap_override`), never a drop-in
    // of the user's for the slice, which `systemctl revert` would delete too.
    let (to, remove, argv) = match change {
        Change::Lift => (State::Lifted, Vec::new(), slice::lift_argv()),
        Change::Restore if before.state == State::Capped => (State::Capped, Vec::new(), Vec::new()),
        Change::Restore => (
            State::Capped,
            before.override_paths.clone(),
            slice::reload_argv(),
        ),
    };

    if dry_run {
        let mut human = String::new();
        for p in &remove {
            let _ = writeln!(human, "  would remove: {p}");
        }
        if argv.is_empty() {
            let _ = writeln!(human, "  nothing to do: the cap is already {}", to.as_str());
        } else {
            let _ = writeln!(human, "  would run: {}\n  nothing changed.", argv.join(" "));
        }
        let plan = Plan {
            from: before.state,
            to,
            remove,
            argv,
        };
        out.emit(command, &plan, true, &human);
        return Exit::Success as i32;
    }

    let result = match change {
        Change::Lift => slice::run(&argv).map(|_| Vec::new()),
        Change::Restore if argv.is_empty() => Ok(Vec::new()),
        Change::Restore => slice::restore(&remove),
    };
    match result {
        Ok(removed) => {
            for p in removed {
                out.say(Level::Info, &format!("removed {p}"));
            }
        }
        Err(e) => return systemctl_error(out, &e, command),
    }

    let after = match slice::status() {
        Ok(st) => st,
        Err(e) => return systemctl_error(out, &e, command),
    };
    match (change, after.state) {
        (Change::Lift, State::Lifted) => out.say(
            Level::Ok,
            "browser cap lifted until you log out; `browser-cap on` restores it",
        ),
        (Change::Restore, State::Capped) if argv.is_empty() => {
            out.say(Level::Ok, "the browser cap is already in force");
        }
        (Change::Restore, State::Capped) => out.say(Level::Ok, "browser cap restored"),
        _ => {
            out.emit(command, &after, false, &render(&after));
            return out.fail(
                &AppError::new(
                    "STATE_UNCHANGED",
                    Exit::Failure,
                    format!(
                        "systemctl succeeded but the cap is {}",
                        after.state.as_str()
                    ),
                    command,
                )
                .with_hint("browser-cap status --json   # see which override is still there"),
            );
        }
    }
    out.emit(command, &after, false, &render(&after));
    Exit::Success as i32
}

fn cmd_schema(out: Out) -> i32 {
    // Hand-written, as in steelbore-vpn: the surface is small and the
    // exit-code table has no derive source.
    let schema = serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "browser-cap",
        "description": "Lift or restore the memory cap on web browsers (app-browsers.slice)",
        "commands": {
            "browser-cap status": {
                "description": "The limits in force, the configured cap, and what the browsers use",
                "privileged": false
            },
            "browser-cap off": {
                "description": "Lift the cap until logout: systemctl --user set-property --runtime app-browsers.slice MemoryHigh=infinity MemoryMax=infinity MemorySwapMax=infinity",
                "privileged": false,
                "idempotent": true,
                "flags": { "--dry-run": "print the systemctl call and change nothing" }
            },
            "browser-cap on": {
                "description": "Restore the configured cap: remove the cap's own overrides (50-MemoryHigh.conf, 50-MemoryMax.conf, 50-MemorySwapMax.conf under systemd/user.control/app-browsers.slice.d/), then systemctl --user daemon-reload; a drop-in of the user's own is never touched",
                "privileged": false,
                "idempotent": true,
                "flags": { "--dry-run": "print the systemctl call and change nothing" }
            },
            "browser-cap schema": { "description": "This document" },
            "browser-cap describe": { "description": "Capability manifest" }
        },
        "data": {
            "status": {
                "type": "object",
                "properties": {
                    "state": { "enum": ["capped", "lifted", "not-configured"] },
                    "unit": { "const": slice::SLICE },
                    "limits": {
                        "description": "In force now, bytes; null is no limit",
                        "properties": {
                            "memory_high": { "type": ["integer", "null"] },
                            "memory_max": { "type": ["integer", "null"] },
                            "memory_swap_max": { "type": ["integer", "null"] }
                        }
                    },
                    "configured": {
                        "description": "As memory.nix wrote them (e.g. \"50%\"); null without a unit file",
                        "type": ["object", "null"]
                    },
                    "memory_current": { "type": ["integer", "null"], "description": "bytes; null while no browser runs" },
                    "swap_current": { "type": ["integer", "null"] },
                    "override_paths": { "type": "array", "items": { "type": "string" } },
                    "override_persistent": { "type": "boolean" }
                }
            },
            "plan": {
                "description": "What on/off --dry-run report",
                "properties": {
                    "from": { "enum": ["capped", "lifted"] },
                    "to": { "enum": ["capped", "lifted"] },
                    "remove": { "type": "array", "items": { "type": "string" } },
                    "argv": { "type": "array", "items": { "type": "string" } }
                }
            }
        },
        "exit_codes": {
            "0": "success, including a change that was already in effect",
            "1": "systemctl failed or could not be run, or the change did not take",
            "2": "usage error",
            "3": "not configured: app-browsers.slice has no unit file (not rebuilt yet)"
        }
    });
    let human = format!("{schema:#}\n");
    out.emit("browser-cap schema", &schema, false, &human);
    Exit::Success as i32
}

fn cmd_describe(out: Out) -> i32 {
    let manifest = serde_json::json!({
        "tool": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "summary": env!("CARGO_PKG_DESCRIPTION"),
        "unit": slice::SLICE,
        "maintainer": output::MAINTAINER,
        "website": output::WEBSITE,
        "capabilities": ["cap-status", "cap-lift", "cap-restore"],
        // The running systemd's own systemctl, from PATH (package.nix says why).
        "external_tools": ["systemctl"],
    });
    let human = format!("{manifest:#}\n");
    out.emit("browser-cap describe", &manifest, false, &human);
    Exit::Success as i32
}

// Rust guideline compliant 2026-05-18
