// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-brightness — one control for the laptop screen's brightness.
//
//   steelbore-brightness get | set 40 | up | down     the command line
//   steelbore-brightness tui                          a slider in a terminal
//   steelbore-brightness popup                        the bar's slider window
//
// The three front ends share one rule set (level.rs): percentages are linear,
// and nothing but `set 0 --force` turns the panel black. The device is the
// kernel's backlight class (backlight.rs); external monitors (DDC/CI) are not
// covered.
//
// Standard §3.1: no `unwrap`/`expect` on a fallible runtime path, no `unsafe`.
// Standard §3.2: serial work, a few small file reads. The slider adds one
// thread, which only waits for a signal so that it can restore the terminal.
//
// Rust guideline compliant 2026-05-18

mod backlight;
mod level;
mod output;
mod popup;
mod term;
mod theme;
mod tui;

use std::io::IsTerminal;
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use serde_json::{json, Value};

use backlight::Backlight;
use level::Level as Change;
use output::{AppError, ColorWhen, Exit, Format, Level, Out};

/// Boxed so the success path stays small.
type Result<T> = std::result::Result<T, Box<AppError>>;

const NAME: &str = env!("CARGO_PKG_NAME");
const ABOUT: &str =
    "Read and set the laptop screen brightness: command line, terminal slider and bar popup.";

/// Overrides the sysfs directory, for tests.
const ROOT_ENV: &str = "STEELBORE_BRIGHTNESS_SYSFS";

/// The fields of a record, in output order.
const FIELDS: [&str; 5] = ["device", "percent", "raw", "max", "changed"];

#[derive(Parser, Debug)]
#[command(
    name = "steelbore-brightness",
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
        "  steelbore-brightness get --json          {\"device\":...,\"percent\":40,...}\n",
        "  steelbore-brightness set 60              Set 60 %\n",
        "  steelbore-brightness set -10             Ten points dimmer (or: down --step 10)\n",
        "  steelbore-brightness up --dry-run --json Show the result, change nothing\n",
        "  steelbore-brightness tui                 Slider in this terminal\n",
        "  steelbore-brightness popup               Open or close the bar's slider\n",
        "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        env!("STEELBORE_OS_URL")
    )
)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "this IS the global flag surface the CLI Standard fixes"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,

    /// The backlight device (see `get`); the panel's by default
    #[arg(long, global = true)]
    device: Option<String>,

    /// Report what would change and change nothing
    #[arg(long, global = true)]
    dry_run: bool,

    /// Emit machine-readable JSON (alias for --format json)
    #[arg(long, global = true)]
    json: bool,

    /// Output format
    #[arg(long, global = true, value_enum)]
    format: Option<Format>,

    /// Restrict the record to these fields (comma-separated)
    #[arg(long, global = true, value_delimiter = ',')]
    fields: Vec<String>,

    /// Force terminal protocols on or off, such as `-keyboard` (also
    /// `SPACECRAFT_TERM_PROTOCOLS`; the flag wins)
    #[arg(
        long,
        global = true,
        value_name = "LIST",
        allow_hyphen_values = true,
        value_parser = term::Request::parse
    )]
    term_protocols: Option<term::Request>,

    /// Steelbore theme slug; the machine's declared theme by default
    #[arg(long, global = true)]
    theme: Option<String>,

    /// Color policy
    #[arg(long, global = true, value_enum, default_value = "auto")]
    color: ColorWhen,

    /// Disable color (equivalent to --color never)
    #[arg(long, global = true)]
    no_color: bool,

    /// Lower the severity floor to info
    #[arg(long, short, global = true, conflicts_with = "quiet")]
    verbose: bool,

    /// Raise the severity floor to errors only
    #[arg(long, short, global = true)]
    quiet: bool,

    /// End human output with NUL instead of newline
    #[arg(long, short = '0', global = true)]
    print0: bool,

    /// Allow `set 0`, which turns the panel black
    #[arg(long, visible_alias = "yes", global = true)]
    force: bool,

    /// Accepted for the shared flag surface; no time is shown to humans
    #[arg(long, global = true)]
    absolute_time: bool,
}

#[derive(clap::Args, Debug, Clone, Copy)]
struct Step {
    /// Percentage points per step
    #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u8).range(1..=100))]
    step: u8,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Show the current brightness
    Get,
    /// Set it: 0-100, +N or -N
    Set {
        #[arg(allow_hyphen_values = true)]
        level: Change,
    },
    /// One step brighter
    Up(Step),
    /// One step dimmer
    Down(Step),
    /// Slider in this terminal
    Tui {
        #[command(flatten)]
        step: Step,
        /// Line-based mode for screen readers (also `SPACECRAFT_A11Y`)
        #[arg(long)]
        accessible: bool,
    },
    /// Open or close the slider window of the eww bar
    Popup {
        #[arg(value_enum, default_value = "toggle")]
        action: popup::Action,
        /// eww config directory; found from the running daemon by default
        #[arg(long)]
        config: Option<PathBuf>,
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
    let code = match run(&cli, out) {
        Ok(()) => Exit::Success as i32,
        Err(e) => out.fail(&e),
    };
    std::process::ExitCode::from(u8::try_from(code).unwrap_or(1))
}

/// A parse failure: `--help` and `--version` as clap renders them, anything
/// else as the structured error when a machine is reading.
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
    let args: Vec<String> = std::env::args().collect();
    let asked_json = args.iter().any(|a| a == "--json" || a == "--format=json")
        || args
            .windows(2)
            .any(|w| w[0] == "--format" && w[1] == "json");
    let out = Out::resolve(
        asked_json.then_some(Format::Json),
        ColorWhen::Auto,
        false,
        false,
    );
    if out.format == Format::Human {
        let _ = e.print();
    } else {
        let detail = e.to_string();
        let first = detail.lines().next().unwrap_or("invalid arguments");
        out.fail(&AppError::new(
            "USAGE",
            Exit::Usage,
            first.trim_start_matches("error: "),
            format!("{NAME} schema --json"),
            NAME,
        ));
    }
    std::process::ExitCode::from(2)
}

fn run(cli: &Cli, out: Out) -> Result<()> {
    let command = |verb: &str| format!("{NAME} {verb}");
    if out.format == Format::Explore && matches!(cli.command, Cmd::Get) {
        if std::io::stdout().is_terminal() && std::env::var_os("AI_AGENT").is_none() {
            return slider(cli, out, 5, false);
        }
        out.say(
            Level::Warn,
            "no interactive terminal; printing JSON instead of the slider",
        );
    }
    match &cli.command {
        Cmd::Get => {
            let cmd = command("get");
            let light = pick(cli.device.as_deref(), &cmd)?;
            report(cli, out, &cmd, &light, false)
        }
        Cmd::Set { level } => change(cli, out, &command("set"), *level),
        Cmd::Up(s) => change(cli, out, &command("up"), Change::Up(s.step)),
        Cmd::Down(s) => change(cli, out, &command("down"), Change::Down(s.step)),
        Cmd::Tui { step, accessible } => slider(cli, out, step.step, *accessible),
        Cmd::Popup { action, config } => show_popup(cli, out, *action, config.clone()),
        Cmd::Schema => {
            emit_document(out, &command("schema"), &schema());
            Ok(())
        }
        Cmd::Describe => {
            let cmd = command("describe");
            let forced = protocols(cli, &cmd)?.keyboard;
            emit_document(out, &cmd, &describe(forced));
            Ok(())
        }
    }
}

/// The `--term-protocols` list laid over the variable's.
fn protocols(cli: &Cli, command: &str) -> Result<term::Request> {
    let env = match std::env::var(term::ENV) {
        Ok(list) => term::Request::parse(&list).map_err(|e| {
            Box::new(AppError::new(
                "USAGE",
                Exit::Usage,
                format!("{}: {e}", term::ENV),
                format!("env -u {} {command}", term::ENV),
                command,
            ))
        })?,
        Err(_) => term::Request::default(),
    };
    Ok(cli.term_protocols.unwrap_or_default().over(env))
}

fn sysfs_root() -> PathBuf {
    std::env::var_os(ROOT_ENV).map_or_else(|| PathBuf::from(backlight::DEFAULT_ROOT), PathBuf::from)
}

fn pick(device: Option<&str>, command: &str) -> Result<Backlight> {
    let mut all = backlight::scan(&sysfs_root()).into_iter();
    let found = match device {
        Some(name) => all.find(|b| b.name == name),
        None => all.next(),
    };
    found.ok_or_else(|| {
        let message = device.map_or_else(
            || {
                "no backlight under /sys/class/backlight (external monitors are not covered)"
                    .to_owned()
            },
            |name| format!("no backlight named {name:?}"),
        );
        Box::new(AppError::new(
            "NOT_FOUND",
            Exit::NotFound,
            message,
            "eza /sys/class/backlight",
            command,
        ))
    })
}

fn change(cli: &Cli, out: Out, command: &str, level: Change) -> Result<()> {
    // Before any write: a rejected argument must leave the backlight alone.
    check_fields(cli, command)?;
    let light = pick(cli.device.as_deref(), command)?;
    let raw = level::target(&light, level, cli.force);
    let changed = raw != light.raw;
    if changed && !cli.dry_run {
        light
            .write(raw)
            .map_err(|e| write_error(&light, &e, command))?;
    }
    // Report the planned level on a dry run, the kernel's own otherwise.
    let after = if cli.dry_run {
        Backlight { raw, ..light }
    } else {
        pick(Some(&light.name), command)?
    };
    report(cli, out, command, &after, changed && !cli.dry_run)
}

fn write_error(light: &Backlight, e: &std::io::Error, command: &str) -> Box<AppError> {
    let path = light.dir.join("brightness");
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        return Box::new(AppError::new(
            "PERMISSION_DENIED",
            Exit::Permission,
            format!("cannot write {}: brightnessctl's udev rule has not applied, or you are not in the video group", path.display()),
            "sudo udevadm trigger --subsystem-match=backlight --action=add",
            command,
        ));
    }
    Box::new(AppError::new(
        "FAILURE",
        Exit::Failure,
        format!("writing {}: {e}", path.display()),
        format!("{NAME} get --json"),
        command,
    ))
}

/// Reject a `--fields` name that no record has.
fn check_fields(cli: &Cli, command: &str) -> Result<()> {
    if let Some(bad) = cli.fields.iter().find(|f| !FIELDS.contains(&f.as_str())) {
        return Err(Box::new(AppError::new(
            "USAGE",
            Exit::Usage,
            format!("unknown field {bad:?}; valid fields: {}", FIELDS.join(",")),
            format!("{command} --json --fields {}", FIELDS.join(",")),
            command,
        )));
    }
    Ok(())
}

fn report(cli: &Cli, out: Out, command: &str, light: &Backlight, changed: bool) -> Result<()> {
    check_fields(cli, command)?;
    let full = json!({
        "device": light.name,
        "percent": light.percent(),
        "raw": light.raw,
        "max": light.max,
        "changed": changed,
    });
    let wanted = |k: &str| cli.fields.is_empty() || cli.fields.iter().any(|f| f == k);
    let record = Value::Object(
        full.as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| wanted(k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    );
    let end = if cli.print0 { '\0' } else { '\n' };
    let human = if cli.fields.is_empty() {
        format!("{}{end}", light.percent())
    } else {
        let cells: Vec<String> = cli
            .fields
            .iter()
            .filter_map(|f| record.get(f.as_str()))
            .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
            .collect();
        format!("{}{end}", cells.join("\t"))
    };
    out.emit(command, &record, &human);
    Ok(())
}

fn slider(cli: &Cli, out: Out, step: u8, accessible: bool) -> Result<()> {
    let command = format!("{NAME} tui");
    let light = pick(cli.device.as_deref(), &command)?;
    let linear = accessible
        || std::env::var_os("SPACECRAFT_A11Y").is_some_and(|v| !v.is_empty() && v != "0");
    let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    if cli.dry_run || (!linear && !terminal) {
        return Err(Box::new(AppError::new(
            "USAGE",
            Exit::Usage,
            "the slider needs an interactive terminal and changes the level",
            format!("{NAME} set 60 --json"),
            &command,
        )));
    }
    let forced = protocols(cli, &command)?.keyboard;
    let mut inputs = theme::Inputs::from_env(cli.theme.clone(), linear);
    inputs.no_color |= cli.no_color || cli.color == ColorWhen::Never;
    let theme = theme::Active::resolve(&inputs);
    out.say(
        Level::Info,
        &format!("theme {} ({})", theme.slug, theme.source),
    );
    let result = if linear {
        // Line in, line out: nothing is probed and no sequence is sent.
        tui::run_linear(light, step)
    } else {
        let closed = term::gate(
            output::is_agent_env(),
            std::env::var("TERM").ok().as_deref(),
        );
        tui::run(light, step, &theme, closed, forced).map(|keyboard| {
            let state = if keyboard.enabled { "on" } else { "off" };
            out.say(
                Level::Info,
                &format!("terminal protocol keyboard: {state} ({})", keyboard.reason),
            );
        })
    };
    result.map_err(|e| {
        Box::new(AppError::new(
            "FAILURE",
            Exit::Failure,
            format!("terminal slider: {e}"),
            format!("{NAME} set 60 --json"),
            &command,
        ))
    })
}

fn show_popup(cli: &Cli, out: Out, action: popup::Action, config: Option<PathBuf>) -> Result<()> {
    let command = format!("{NAME} popup");
    let Some(dir) = popup::running_config(config) else {
        return Err(Box::new(AppError::new(
            "NOT_FOUND",
            Exit::NotFound,
            "no eww bar is running here; the popup slider belongs to the Niri, Margo and LeftWM bars",
            format!("{NAME} tui"),
            &command,
        )));
    };
    if !cli.dry_run {
        popup::run(&dir, action).map_err(|e| {
            Box::new(AppError::new(
                "FAILURE",
                Exit::Failure,
                e,
                format!("eww --config {} logs", dir.display()),
                &command,
            ))
        })?;
    }
    let record = json!({
        "action": action.name(),
        "config": dir.display().to_string(),
        "done": !cli.dry_run,
    });
    // Silent for a human: the window is the output.
    out.emit(&command, &record, "");
    Ok(())
}

fn emit_document(out: Out, command: &str, doc: &Value) {
    out.emit(command, doc, &format!("{doc:#}\n"));
}

fn schema() -> Value {
    let record = json!({
        "type": "object",
        "properties": {
            "device": { "type": "string" },
            "percent": { "type": "integer", "minimum": 0, "maximum": 100 },
            "raw": { "type": "integer", "minimum": 0 },
            "max": { "type": "integer", "minimum": 1 },
            "changed": { "type": "boolean" }
        }
    });
    let step =
        json!({ "--step": { "type": "integer", "minimum": 1, "maximum": 100, "default": 5 } });
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": NAME,
        "description": ABOUT,
        "commands": {
            "steelbore-brightness get": { "description": "Read the level; changes nothing", "record": record },
            "steelbore-brightness set": {
                "description": "Set the level",
                "args": { "level": { "type": "string", "pattern": "^[+-]?[0-9]{1,3}(\\.[0-9]+)?%?$", "description": "0-100, +N or -N" } },
                "record": record
            },
            "steelbore-brightness up": { "description": "One step brighter", "flags": step, "record": record },
            "steelbore-brightness down": { "description": "One step dimmer", "flags": step, "record": record },
            "steelbore-brightness tui": { "description": "Interactive slider; needs a terminal", "flags": { "--accessible": { "type": "boolean" } } },
            "steelbore-brightness popup": {
                "description": "Show or hide the eww slider window",
                "args": { "action": { "enum": ["toggle", "open", "close"], "default": "toggle" } },
                "flags": { "--config": { "type": "string" } }
            },
            "steelbore-brightness schema": { "description": "This document" },
            "steelbore-brightness describe": { "description": "Capability manifest" }
        },
        "global_flags": ["--device", "--dry-run", "--term-protocols", "--theme", "--json", "--format human|json|jsonl|yaml|csv|explore", "--fields", "--color", "--no-color", "--verbose", "--quiet", "--print0", "--force|--yes", "--absolute-time"],
        "environment": {
            "STEELBORE_BRIGHTNESS_SYSFS": "directory to scan instead of /sys/class/backlight (tests)",
            "SPACECRAFT_TERM_PROTOCOLS": "as --term-protocols, which wins over it"
        },
        "exit_codes": {
            "0": "success",
            "1": "general failure",
            "2": "usage error",
            "3": "not found (no backlight, or no running eww bar for popup)",
            "4": "permission denied"
        }
    })
}

fn describe(keyboard: Option<bool>) -> Value {
    let keyboard = match keyboard {
        Some(true) => "forced on",
        Some(false) => "forced off",
        None => "probed when the slider starts",
    };
    json!({
        "tool": NAME,
        "version": env!("CARGO_PKG_VERSION"),
        "summary": ABOUT,
        "maintainer": output::MAINTAINER,
        "website": output::WEBSITE,
        "capabilities": ["brightness-get", "brightness-set", "brightness-tui", "brightness-popup"],
        "reads": [backlight::DEFAULT_ROOT],
        "writes": ["/sys/class/backlight/<device>/brightness"],
        "privileges": "none as root; brightnessctl's udev rule gives the video group write access",
        "term_protocols": {
            "flag": "--term-protocols",
            "environment": term::ENV,
            "names": term::NAMES,
            "keyboard": keyboard,
            "not_used": &term::NAMES[1..],
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_flag_surface_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn set_reads_both_forms_of_a_relative_level() {
        for args in [
            ["x", "set", "+10"].as_slice(),
            &["x", "set", "-10", "--dry-run"],
        ] {
            assert!(Cli::try_parse_from(args).is_ok(), "{args:?}");
        }
        assert!(Cli::try_parse_from(["x", "set", "200"]).is_err());
    }
}
