// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-touchpad-toggle — turn the laptop touchpad off and on, the same way in
// every desktop session.
//
//   steelbore-touchpad-toggle toggle        flip it (what the key runs)
//   steelbore-touchpad-toggle on | off      set it
//   steelbore-touchpad-toggle status --json state and devices, for a bar or an agent
//
// The one mechanism is the kernel's input `inhibited` attribute
// (sysfs.rs): below evdev, so GNOME, Plasma, COSMIC, Niri, LeftWM and Margo
// all stop receiving the touchpad's events together, on X11 and on Wayland.
// The price is that a desktop's own touchpad switch (GNOME Settings, KDE's
// touchpad page) does not show it as off.
//
// There is no daemon and no root: a udev rule (modules/hardware/touchpad.nix)
// gives the `input` group write access to that one attribute. The state is
// the kernel's own flag, so it resets at boot, which is the touchpad's safe
// default, and `status` can never disagree with what the hardware does.
//
// Standard §3.1: no `unwrap`/`expect` on a fallible runtime path; there is no
// `unsafe` code. Standard §3.2: single-threaded; the work is a few file
// writes.
//
// Rust guideline compliant 2026-12-20

mod output;
mod sysfs;

use std::path::PathBuf;
use std::process::Command;

use clap::{Parser, Subcommand};
use serde_json::{json, Value};

use output::{AppError, ColorWhen, Exit, Format, Level, Out};
use sysfs::Touchpad;

const ABOUT: &str = "Turn the laptop touchpad off and on in every desktop session, through the kernel's input `inhibited` flag.";

/// Overrides the sysfs directory; tests and `--help` examples use it.
const ROOT_ENV: &str = "STEELBORE_TOUCHPAD_SYSFS";

/// The fields of a `status` or switch record, in output order.
const FIELDS: [&str; 3] = ["state", "changed", "devices"];

/// `notify-send` from Nix when packaged (a store path), the bare name for a
/// `cargo build` outside Nix.
const NOTIFY_SEND: &str = match option_env!("STEELBORE_NOTIFY_SEND") {
    Some(p) => p,
    None => "notify-send",
};

#[derive(Parser, Debug)]
#[command(
    name = "steelbore-touchpad-toggle",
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
        "  steelbore-touchpad-toggle toggle                 Flip it and say so in a notification\n",
        "  steelbore-touchpad-toggle off --no-notify        Switch it off quietly\n",
        "  steelbore-touchpad-toggle on --dry-run --json    Show what would change, change nothing\n",
        "  steelbore-touchpad-toggle status --json          {\"state\":\"on\",\"devices\":[...]}\n",
        "  steelbore-touchpad-toggle status --fields state  Just the word: on, off or mixed\n",
        "  steelbore-touchpad-toggle schema                 JSON Schema of this command surface\n",
        "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        env!("STEELBORE_OS_URL")
    )
)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "this IS the global flag surface the CLI Standard fixes; enums would only rename the same switches"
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

    /// Restrict the record to these fields (comma-separated)
    #[arg(long, global = true, value_delimiter = ',')]
    fields: Vec<String>,

    /// Colour policy
    #[arg(long, global = true, value_enum, default_value = "auto")]
    color: ColorWhen,

    /// Disable colour (equivalent to --color never)
    #[arg(long, global = true)]
    no_color: bool,

    /// Lower the severity floor to info
    #[arg(long, short, global = true, conflicts_with = "quiet")]
    verbose: bool,

    /// Raise the severity floor to errors only
    #[arg(long, short, global = true)]
    quiet: bool,
}

/// Options the three commands that change something share.
#[derive(clap::Args, Debug)]
struct Switch {
    /// Only the touchpad with exactly this kernel name (see `status`)
    #[arg(long)]
    device: Option<String>,

    /// Report what would change and change nothing
    #[arg(long)]
    dry_run: bool,

    /// Do not send a desktop notification
    #[arg(long)]
    no_notify: bool,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Switch the touchpad off if any is on, otherwise on
    Toggle(Switch),
    /// Switch the touchpad on
    On(Switch),
    /// Switch the touchpad off
    Off(Switch),
    /// Show whether the touchpad is on
    Status {
        /// Only the touchpad with exactly this kernel name
        #[arg(long)]
        device: Option<String>,
    },
    /// Emit the JSON Schema of the command surface
    Schema,
    /// Emit a compact capability manifest
    Describe,
}

fn main() -> std::process::ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => return usage_error(&e),
    };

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

    let code = match &cli.command {
        Cmd::Toggle(s) => cmd_switch(out, &cli.fields, s, Mode::Toggle, "steelbore-touchpad-toggle toggle"),
        Cmd::On(s) => cmd_switch(out, &cli.fields, s, Mode::On, "steelbore-touchpad-toggle on"),
        Cmd::Off(s) => cmd_switch(out, &cli.fields, s, Mode::Off, "steelbore-touchpad-toggle off"),
        Cmd::Status { device } => cmd_status(out, &cli.fields, device.as_deref()),
        Cmd::Schema => cmd_schema(out),
        Cmd::Describe => cmd_describe(out),
    };

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "exit codes are 0..=4 by construction; the enum has no other values"
    )]
    std::process::ExitCode::from(code as u8)
}

/// A parse failure. `--help` and `--version` print as clap renders them;
/// every real usage error becomes the structured error object in machine
/// mode, so an agent gets `hint` and exit 2 rather than prose.
fn usage_error(e: &clap::Error) -> std::process::ExitCode {
    use clap::error::ErrorKind;
    if matches!(
        e.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    ) {
        let _ = e.print();
        return std::process::ExitCode::from(if e.use_stderr() { 2 } else { 0 });
    }
    // The flags were not parsed, so read the format request off argv.
    let args: Vec<String> = std::env::args().collect();
    let asked = |f: &str| {
        args.iter().any(|a| a == &format!("--format={f}"))
            || args.windows(2).any(|w| w[0] == "--format" && w[1] == f)
    };
    let format = if args.iter().any(|a| a == "--json") || asked("json") {
        Some(Format::Json)
    } else if asked("jsonl") {
        Some(Format::Jsonl)
    } else if asked("human") {
        Some(Format::Human)
    } else {
        None
    };
    let out = Out::resolve(format, ColorWhen::Auto, false, false);
    if out.format == Format::Human {
        let _ = e.print();
        return std::process::ExitCode::from(2);
    }
    let detail = e.to_string();
    let first = detail.lines().next().unwrap_or("invalid arguments");
    out.fail(&AppError::new(
        "USAGE",
        Exit::Usage,
        first.trim_start_matches("error: "),
        "steelbore-touchpad-toggle schema --json   # lists every command, flag and bound",
        &args.join(" "),
    ));
    std::process::ExitCode::from(2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Toggle,
    On,
    Off,
}

/// Whether the devices should end up inhibited. Toggle turns everything off
/// if any touchpad is still on, so a half-and-half state (an external pad)
/// settles to one state on the first press.
fn target_inhibited(mode: Mode, pads: &[Touchpad]) -> bool {
    match mode {
        Mode::On => false,
        Mode::Off => true,
        Mode::Toggle => pads.iter().any(|p| !p.inhibited),
    }
}

/// `on`, `off` or `mixed`.
fn state_word(pads: &[Touchpad]) -> &'static str {
    let off = pads.iter().filter(|p| p.inhibited).count();
    if off == 0 {
        "on"
    } else if off == pads.len() {
        "off"
    } else {
        "mixed"
    }
}

fn sysfs_root() -> PathBuf {
    std::env::var_os(ROOT_ENV).map_or_else(|| PathBuf::from(sysfs::DEFAULT_ROOT), PathBuf::from)
}

fn devices_json(pads: &[Touchpad]) -> Value {
    Value::Array(
        pads.iter()
            .map(|p| {
                json!({
                    "name": p.name,
                    "path": p.dir.display().to_string(),
                    "enabled": !p.inhibited,
                })
            })
            .collect(),
    )
}

/// The touchpads to act on: all of them, or the one named. Returns the
/// structured error when there is none, so `main` stays a plain dispatch.
fn pick(out: Out, device: Option<&str>, command: &str) -> Result<Vec<Touchpad>, i32> {
    let all = sysfs::scan(&sysfs_root());
    let pads: Vec<Touchpad> = match device {
        Some(name) => all.iter().filter(|p| p.name == name).cloned().collect(),
        None => all.clone(),
    };
    if !pads.is_empty() {
        return Ok(pads);
    }
    let (message, hint) = if let Some(name) = device {
        (
            format!("no touchpad named {name:?}"),
            format!(
                "steelbore-touchpad-toggle status --json --fields devices   # names: {}",
                all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")
            ),
        )
    } else {
        (
            "no touchpad found under /sys/class/input (or the kernel is older than 5.6 and has no `inhibited` flag)".to_owned(),
            "libinput list-devices   # a touchpad shows 'Capabilities: pointer gesture'".to_owned(),
        )
    };
    Err(out.fail(&AppError::new(
        "NOT_FOUND",
        Exit::NotFound,
        message,
        hint,
        command,
    )))
}

fn cmd_switch(out: Out, fields: &[String], opts: &Switch, mode: Mode, command: &str) -> i32 {
    let pads = match pick(out, opts.device.as_deref(), command) {
        Ok(p) => p,
        Err(code) => return code,
    };
    let want = target_inhibited(mode, &pads);
    let changed = pads.iter().any(|p| p.inhibited != want);

    if !opts.dry_run {
        for pad in &pads {
            if let Err(e) = pad.set_inhibited(want) {
                return write_failure(out, pad, &e, command);
            }
        }
    }

    // Report the state the kernel now has, not the one we meant to set.
    let after = if opts.dry_run {
        pads.iter()
            .map(|p| Touchpad {
                inhibited: want,
                ..p.clone()
            })
            .collect()
    } else {
        let now = sysfs::scan(&sysfs_root());
        pads.iter()
            .filter_map(|p| now.iter().find(|n| n.dir == p.dir).cloned())
            .collect::<Vec<_>>()
    };
    let state = state_word(&after);
    let record = json!({
        "state": state,
        "changed": changed && !opts.dry_run,
        "devices": devices_json(&after),
    });
    if let Err(code) = emit_record(out, command, record, fields, state) {
        return code;
    }

    if changed && !opts.dry_run && !opts.no_notify {
        notify(out, state);
    }
    Exit::Success as i32
}

/// A failed write, with the fix that works for the common cause.
fn write_failure(out: Out, pad: &Touchpad, e: &std::io::Error, command: &str) -> i32 {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        return out.fail(&AppError::new(
            "PERMISSION_DENIED",
            Exit::Permission,
            format!(
                "cannot write {}: the udev rule that gives the input group access has not applied",
                pad.flag().display()
            ),
            "sudo udevadm trigger --subsystem-match=input --action=change   # needs steelbore.touchpad.enable = true and `input` group membership",
            command,
        ));
    }
    out.fail(&AppError::new(
        "FAILURE",
        Exit::Failure,
        format!("writing {}: {e}", pad.flag().display()),
        "steelbore-touchpad-toggle status --json",
        command,
    ))
}

fn cmd_status(out: Out, fields: &[String], device: Option<&str>) -> i32 {
    const CMD: &str = "steelbore-touchpad-toggle status";
    let pads = match pick(out, device, CMD) {
        Ok(p) => p,
        Err(code) => return code,
    };
    let state = state_word(&pads);
    let record = json!({
        "state": state,
        "devices": devices_json(&pads),
    });
    match emit_record(out, CMD, record, fields, state) {
        Ok(()) => Exit::Success as i32,
        Err(code) => code,
    }
}

/// Apply `--fields`, then print. The human rendering is the state word, or
/// the selected fields tab-separated, so `status` is one `cut -f` from a script.
fn emit_record(
    out: Out,
    command: &str,
    record: Value,
    fields: &[String],
    state: &str,
) -> Result<(), i32> {
    let selected = match output::select_fields(vec![record], fields, &FIELDS) {
        Ok(mut r) => r.pop().unwrap_or(Value::Null),
        Err(bad) => {
            return Err(out.fail(&AppError::new(
                "USAGE",
                Exit::Usage,
                format!("unknown field {bad:?}; valid fields: {}", FIELDS.join(",")),
                format!("{command} --json --fields {}", FIELDS.join(",")),
                command,
            )))
        }
    };
    let human = if fields.is_empty() {
        format!("{state}\n")
    } else {
        let cells: Vec<String> = fields
            .iter()
            .filter_map(|f| selected.get(f.as_str()))
            .map(|v| match v {
                Value::String(t) => t.clone(),
                other => other.to_string(),
            })
            .collect();
        format!("{}\n", cells.join("\t"))
    };
    out.emit(command, &selected, &human);
    Ok(())
}

/// A desktop notification through `notify-send`, which reaches whichever
/// daemon the session runs (dunst, GNOME Shell, Plasma, COSMIC). Never fatal:
/// the touchpad has already changed, and a session with no daemon is a normal
/// case (a TTY, an SSH login).
fn notify(out: Out, state: &str) {
    let (summary, icon) = match state {
        "off" => ("Touchpad off", "input-touchpad-off"),
        "on" => ("Touchpad on", "input-touchpad"),
        _ => ("Touchpad partly on", "input-touchpad"),
    };
    let sent = Command::new(NOTIFY_SEND)
        .args([
            "--app-name=Touchpad",
            "--expire-time=1500",
            // dunst replaces a notification with the same tag, so a quick
            // double press shows one popup, not two.
            "--hint=string:x-dunst-stack-tag:steelbore-touchpad-toggle",
            "--hint=string:synchronous:steelbore-touchpad-toggle",
            "--icon",
            icon,
            summary,
        ])
        .status();
    match sent {
        Ok(s) if s.success() => {}
        Ok(s) => out.say(Level::Info, &format!("notify-send exited with {s}")),
        Err(e) => out.say(Level::Info, &format!("no notification sent: {e}")),
    }
}

fn cmd_schema(out: Out) -> i32 {
    // Hand-written, as reticle's is: the surface is small, and the exit-code
    // table has no derive source.
    let switch_flags = json!({
        "--device": { "type": "string", "description": "exact kernel name, from `status`" },
        "--dry-run": { "type": "boolean" },
        "--no-notify": { "type": "boolean" }
    });
    let record = json!({
        "type": "object",
        "properties": {
            "state": { "enum": ["on", "off", "mixed"] },
            "changed": { "type": "boolean", "description": "switch commands only" },
            "devices": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "path": { "type": "string" },
                        "enabled": { "type": "boolean" }
                    }
                }
            }
        }
    });
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "steelbore-touchpad-toggle",
        "description": ABOUT,
        "commands": {
            "steelbore-touchpad-toggle toggle": {
                "description": "Off if any touchpad is on, otherwise on",
                "flags": switch_flags,
                "record": record
            },
            "steelbore-touchpad-toggle on": { "description": "Switch the touchpad on", "flags": switch_flags, "record": record },
            "steelbore-touchpad-toggle off": { "description": "Switch the touchpad off", "flags": switch_flags, "record": record },
            "steelbore-touchpad-toggle status": {
                "description": "Whether the touchpad is on; read-only",
                "flags": { "--device": { "type": "string" } },
                "record": record
            },
            "steelbore-touchpad-toggle schema": { "description": "This document" },
            "steelbore-touchpad-toggle describe": { "description": "Capability manifest" }
        },
        "global_flags": ["--json", "--format human|json|jsonl", "--fields", "--color", "--no-color", "--verbose", "--quiet"],
        "environment": { "STEELBORE_TOUCHPAD_SYSFS": "directory to scan instead of /sys/class/input (tests)" },
        "exit_codes": {
            "0": "success",
            "1": "general failure",
            "2": "usage error",
            "3": "not found (no touchpad, or none with that name)",
            "4": "permission denied (the udev rule has not applied)"
        }
    });
    out.emit(
        "steelbore-touchpad-toggle schema",
        &schema,
        &format!("{schema:#}\n"),
    );
    Exit::Success as i32
}

fn cmd_describe(out: Out) -> i32 {
    let manifest = json!({
        "tool": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "summary": ABOUT,
        "maintainer": output::MAINTAINER,
        "website": output::WEBSITE,
        "capabilities": ["touchpad-toggle", "touchpad-on", "touchpad-off", "touchpad-status", "notification"],
        "reads": [sysfs::DEFAULT_ROOT],
        "writes": ["/sys/class/input/inputN/inhibited"],
        "privileges": "none as root; the udev rule in steelbore.touchpad gives the input group write access to the inhibited attribute",
    });
    out.emit(
        "steelbore-touchpad-toggle describe",
        &manifest,
        &format!("{manifest:#}\n"),
    );
    Exit::Success as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use std::path::Path;

    fn pad(inhibited: bool) -> Touchpad {
        Touchpad {
            name: "Pad".to_owned(),
            dir: Path::new("/x/input3").to_path_buf(),
            inhibited,
        }
    }

    #[test]
    fn the_flag_surface_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn an_unknown_subcommand_is_a_usage_error() {
        assert!(Cli::try_parse_from(["steelbore-touchpad-toggle", "frobnicate"]).is_err());
    }

    #[test]
    fn toggle_turns_an_on_pad_off_and_an_off_pad_on() {
        assert!(target_inhibited(Mode::Toggle, &[pad(false)]));
        assert!(!target_inhibited(Mode::Toggle, &[pad(true)]));
    }

    #[test]
    fn toggle_settles_a_mixed_state_to_off() {
        assert!(target_inhibited(Mode::Toggle, &[pad(true), pad(false)]));
    }

    #[test]
    fn on_and_off_ignore_the_current_state() {
        assert!(!target_inhibited(Mode::On, &[pad(true)]));
        assert!(target_inhibited(Mode::Off, &[pad(false)]));
    }

    #[test]
    fn the_state_word_names_all_three_cases() {
        assert_eq!(state_word(&[pad(false)]), "on");
        assert_eq!(state_word(&[pad(true)]), "off");
        assert_eq!(state_word(&[pad(true), pad(false)]), "mixed");
    }
}
