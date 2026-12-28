// SPDX-License-Identifier: GPL-3.0-or-later
//
// preflight — Steelbore OS rebuild orchestrator.
//
// Preflight checks, the switch, postflight accounting. A Rust port of the
// Nushell `rebuild` (users/mj/rebuild-classic.nu, embedded by users/mj/shell.nix) and
// scripts/rebuild-classic.sh, which it is meant to replace as the single
// implementation rather than join as a third one: two copies of this sequence
// already drifted, and AGENTS.md still has to say "change one and change all
// three". Retiring the two shells is the remaining step; docs/rebuild.md
// describes the deprecation question both open with today.
//
// What it adds over both: disk accounting is a first-class step rather than a
// pair of `df` banners. The report is always emitted; reclamation happens on
// `--reclaim`, or unasked when free space is low enough that the switch would
// likely fail part-way (see disk::LOW_WATER_BYTES).
//
// Standard §3.1: no `unwrap`/`expect` on any fallible runtime path. Subprocess
// and filesystem failures are recorded as step outcomes and reported, because a
// probe that cannot run is information, not a reason to abandon a rebuild.
//
// `mimalloc` (M-MIMALLOC-APPS) is intentionally omitted: this process allocates
// a few hundred small strings and then blocks in `waitpid` for minutes. There
// is no allocation hot path to speed up, and the allocator would be pure
// closure weight on a tool whose whole job is to run other programs.

// The schema document is one large json! literal, and each flag entry is a level of
// macro recursion.
#![recursion_limit = "256"]

mod ai_tools;
mod appimages;
mod auth;
mod deps_commit;
mod disk;
mod git_sync;
mod help;
mod net;
mod notify;
mod output;
mod progress;
mod scratch;
mod shaped;
mod sleep_lock;
mod sources;
mod steps;
mod term;
mod theme;
mod ui;

use std::fmt::Write as _;

use clap::{Parser, Subcommand};

use output::{AppError, ColorWhen, Exit, Format, Level, Out, UiRequest};

/// One-line summary for `--help` and `describe`. The OS name (and the URL in
/// the help text below) come from lib/identity.nix via build.rs, so this
/// binary never restates them; Cargo.toml's static `description` cannot.
const ABOUT: &str = concat!(
    env!("STEELBORE_OS_NAME"),
    " rebuild orchestrator: preflight checks, the switch, postflight disk accounting."
);

#[derive(Parser, Debug)]
#[command(
    name = "preflight",
    version,
    // §15.2 requires --version to carry the maintainer and the project URL.
    // clap's bare `version` prints name + number only, so the attribution goes
    // in long_version, which is what both -V and --version render.
    long_version = concat!(
        env!("CARGO_PKG_VERSION"), "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        "Copyright (C) 2026 Mohamed Hammad & Spacecraft Software  |  License: GPL-3.0-or-later\n",
        env!("STEELBORE_OS_URL")
    ),
    about = ABOUT,
    after_help = concat!(
        "EXAMPLES (rebuild):\n",
        "  preflight                             Full rebuild: sync with origin, update, switch, mirror, report\n",
        "  preflight --dry                       Dry-build only; no GC, no mirror, no deletion (alias: --dry-run)\n",
        "  preflight -b, --branch <NAME>         Switch to origin's <NAME> first (testing a PR), then rebuild\n",
        "  preflight --no-sync                   Skip the fetch; build the checkout exactly as it is\n",
        "  preflight --resume                    Finish a run stopped at the switch's password prompt\n",
        "  preflight --trace                     Pass --show-trace --verbose to the build\n",
        "\n",
        "EXAMPLES (updates):\n",
        "  preflight --no-update                 Skip `nix flake update` (alias: --no-upgrade)\n",
        "  preflight --update-all                Also vendored pins, AI tools, AppImages and Flatpaks\n",
        "                                        (aliases: --full-update, --full-upgrade, --upgrade-all)\n",
        "  preflight --update-vendored           Also bump pinned upstream binaries (alias: --upgrade-vendored)\n",
        "  preflight --update-ai-tools           Also run the out-of-band AI tools' updaters (alias: --upgrade-ai-tools)\n",
        "  preflight --update-appimages          Also apply Gear Lever's AppImage updates (alias: --upgrade-appimages)\n",
        "  preflight --update-all --no-appimages Update everything except AppImages\n",
        "  preflight --update-flatpaks           Also update Flatpaks after the switch (alias: --upgrade-flatpaks)\n",
        "  preflight --no-flatpak                Skip the detached Flatpak update\n",
        "  preflight --detach-flatpak            Start the Flatpak update and return instead of following it\n",
        "  preflight --skills-only               Bump only `construct` and switch; skip GC and mirror\n",
        "  preflight --no-commit                 Leave the bumps uncommitted instead of committing them\n",
        "\n",
        "EXAMPLES (maintenance):\n",
        "  preflight --no-gc                     Skip garbage collection and the journal vacuum\n",
        "  preflight --gc-all                    Collect every old generation (no rollback)\n",
        "  preflight --journal-days <DAYS>       Keep this many days of journal (default: 7)\n",
        "  preflight --reclaim                   Reclaim safe caches before the switch\n",
        "  preflight --no-network-wait           Do not pause with no network (default: wait until it is back)\n",
        "  preflight --repair-scratch            Restart a broken /mnt/nix-tmp (dead build drive) instead of stopping\n",
        "  preflight --mcp-deploy                Also deploy MCP host configs after the switch\n",
        "\n",
        "EXAMPLES (output):\n",
        "  preflight -E, --tui                   Full-screen TUI, the default at a terminal (alias: --format explore)\n",
        "  preflight --cli                       Line output with a status bar instead (alias: --format human)\n",
        "  preflight --json                      Machine-readable JSON (alias: --format json)\n",
        "  preflight disk report --format jsonl  One record per line; also yaml and csv\n",
        "  preflight disk report --json --fields path,available_bytes   Trim the payload\n",
        "  preflight disk report --format jsonl --print0 | xargs -0 ...  NUL-delimited records (-0)\n",
        "  preflight disk reclaim --force        Same as --yes: apply instead of reporting\n",
        "  preflight --absolute-time             Accepted for parity; preflight prints no relative times\n",
        "  preflight --theme <SLUG>              Colour palette, e.g. steelbore-blue (default: steelbore)\n",
        "  preflight --color <WHEN>              Colour: auto, always or never; --no-color is --color never\n",
        "  preflight -v, --verbose               Show info lines too; -q, --quiet shows errors only\n",
        "  preflight --accessible                Linear output for screen readers; --no-accessible overrides hints\n",
        "  preflight --no-notify                 No desktop, terminal or Zellij alert while a password prompt waits\n",
        "  preflight --term-protocols <LIST>     Force terminal protocols on (+name) or off (-name)\n",
        "\n",
        "EXAMPLES (subcommands):\n",
        "  preflight flatpak status              Whether a Flatpak update is running, and how far it has got\n",
        "  preflight flatpak watch               Follow a running Flatpak update with a progress bar\n",
        "  preflight appimage status             Which AppImages have updates (asks Gear Lever)\n",
        "  preflight disk report --json          Machine-readable free space and reclaimable bytes\n",
        "  preflight disk reclaim --yes          Reclaim safe caches now (a dry run without --yes)\n",
        "  preflight schema                      JSON Schema of the command surface; describe: capability manifest\n",
        "\n",
        "ENVIRONMENT:\n",
        "  PREFLIGHT_PRIVILEGE_TOOL=auto|sudo|doas|run0   Privilege helper (default: auto); credential\n",
        "                                                 expiry follows system policy\n",
        "  SPACECRAFT_A11Y=1                              Accessible mode, as --accessible\n",
        "  SPACECRAFT_TERM_PROTOCOLS=<LIST>               As --term-protocols, which beats it\n",
        "  SPACECRAFT_THEME=<SLUG>                        Theme, as --theme, which beats it\n",
        "  NO_COLOR, TERM=dumb                            No colour (steelbore-mono), and accessible mode\n",
        "  AI_AGENT, AGENT, CI                            Plain output for agents: no TUI, bars or spinners\n",
        "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        env!("STEELBORE_OS_URL")
    )
)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "this IS the flag surface; enums here would only rename the same independent switches"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,

    /// Emit machine-readable JSON (alias for --format json)
    #[arg(help_heading = "Output", long, global = true)]
    json: bool,

    /// Output format
    #[arg(help_heading = "Output", long, global = true, value_enum)]
    format: Option<Format>,

    /// Restrict the payload to these fields (comma-separated), to save tokens
    #[arg(
        help_heading = "Output",
        long,
        global = true,
        value_delimiter = ',',
        value_name = "FIELDS"
    )]
    fields: Vec<String>,

    /// NUL-delimit records (jsonl) or lines (human) instead of newline, for `xargs -0`
    #[arg(help_heading = "Output", long = "print0", short = '0', global = true)]
    print0: bool,

    /// Do not render times relative to now (accepted for CLI Standard parity: preflight prints no relative times, and every machine timestamp is already absolute UTC)
    #[arg(help_heading = "Output", long, global = true)]
    absolute_time: bool,

    /// Skip confirmation: apply what a destructive command would only report (disk reclaim)
    #[arg(help_heading = "Output", long, visible_alias = "force", global = true)]
    yes: bool,

    /// Theme slug (Standard §11.6), e.g. steelbore-blue; beats `SPACECRAFT_THEME` and the `theme.toml` declarations. Unknown slugs fall through
    #[arg(help_heading = "Output", long, global = true, value_name = "SLUG")]
    theme: Option<String>,

    /// Colour policy
    #[arg(
        help_heading = "Output",
        long,
        global = true,
        value_enum,
        default_value = "auto"
    )]
    color: ColorWhen,

    /// Disable colour (equivalent to --color never)
    #[arg(help_heading = "Output", long, global = true)]
    no_color: bool,

    /// Lower the severity floor to info
    #[arg(
        help_heading = "Output",
        long,
        short,
        global = true,
        conflicts_with = "quiet"
    )]
    verbose: bool,

    /// Raise the severity floor to errors only
    #[arg(help_heading = "Output", long, short, global = true)]
    quiet: bool,

    /// Dry-build; make no changes
    #[arg(help_heading = "Rebuild", long, visible_alias = "dry-run")]
    dry: bool,

    /// Build the checkout as it is: skip the git fetch and fast-forward
    #[arg(help_heading = "Rebuild", long)]
    no_sync: bool,

    /// Switch the checkout to this branch from origin before building (e.g. a PR branch)
    #[arg(help_heading = "Rebuild", long, short = 'b', value_name = "NAME", value_parser = git_sync::parse_branch, conflicts_with = "no_sync")]
    branch: Option<String>,

    /// Skip `nix flake update`
    #[arg(help_heading = "Updates", long, visible_alias = "no-upgrade")]
    no_update: bool,

    /// Update everything: every flake input (as always), vendored pins, out-of-band AI tools, AppImages and Flatpaks; implies --update-vendored, --update-ai-tools, --update-appimages and --update-flatpaks
    // `--full-update` is the spelling people reach for. Without the alias,
    // clap's did-you-mean answered it with `--no-update` -- the opposite
    // request, which a user following the tip would have run. Every update
    // flag also takes `upgrade`, the word apt, dnf and pacman users type.
    #[arg(help_heading = "Updates", long, visible_aliases = ["full-update", "full-upgrade", "upgrade-all"], conflicts_with_all = ["no_update", "skills_only"])]
    update_all: bool,

    /// Also bump the version+hash-pinned upstream binaries (`nix run .#update-vendored`)
    #[arg(
        help_heading = "Updates",
        long,
        visible_alias = "upgrade-vendored",
        conflicts_with = "skills_only"
    )]
    update_vendored: bool,

    /// Also run the self-updaters of the AI tools installed outside Nix (claude update, opencode upgrade, …)
    #[arg(
        help_heading = "Updates",
        long,
        visible_alias = "upgrade-ai-tools",
        conflicts_with = "skills_only"
    )]
    update_ai_tools: bool,

    /// Check for and apply the AppImage updates Gear Lever finds
    #[arg(help_heading = "Updates", long, visible_alias = "upgrade-appimages", conflicts_with_all = ["skills_only", "no_appimages"])]
    update_appimages: bool,

    /// Skip the AppImage updates that --update-all (--full-update) would apply
    #[arg(help_heading = "Updates", long)]
    no_appimages: bool,

    /// Leave the bumped flake.lock and vendored pins uncommitted (default: commit them on a chore/deps-bump-<date> branch after a successful switch)
    #[arg(help_heading = "Updates", long)]
    no_commit: bool,

    /// Finish a run stopped at the switch's password prompt: switch the system it built and commit the bumps it recorded
    #[arg(help_heading = "Rebuild", long, conflicts_with_all = ["dry", "branch", "update_all", "update_vendored", "update_ai_tools", "skills_only", "update_appimages"])]
    resume: bool,

    /// Skip garbage collection and journal vacuum
    #[arg(help_heading = "Maintenance", long)]
    no_gc: bool,

    /// Carry on when the binary cache is unreachable, instead of pausing before the update checks and the build until it answers (for an offline build whose inputs are already here)
    #[arg(help_heading = "Rebuild", long)]
    no_network_wait: bool,

    /// Pass --show-trace --verbose to nixos-rebuild
    #[arg(help_heading = "Rebuild", long)]
    trace: bool,

    /// Bump only `construct`; skip GC, the /etc/nixos mirror and the mcpctl probe
    #[arg(help_heading = "Updates", long)]
    skills_only: bool,

    /// Skip the detached Flatpak update
    #[arg(help_heading = "Updates", long)]
    no_flatpak: bool,

    /// Also update Flatpaks after a successful system switch
    #[arg(help_heading = "Updates", long, visible_alias = "upgrade-flatpaks", conflicts_with_all = ["skills_only", "no_flatpak"])]
    update_flatpaks: bool,

    /// Start a requested Flatpak update and return instead of following its progress (always the case off a terminal)
    #[arg(help_heading = "Updates", long, conflicts_with = "no_flatpak")]
    detach_flatpak: bool,

    /// Reclaim safe caches before the switch (implied when /nix is low)
    #[arg(help_heading = "Maintenance", long)]
    reclaim: bool,

    /// When /mnt/nix-tmp is unusable (read-only, or its drive gone), restart nix-tmp-loop.service instead of stopping before the switch
    #[arg(help_heading = "Maintenance", long)]
    repair_scratch: bool,

    /// Collect every old generation (nix-collect-garbage -d) instead of keeping a week
    #[arg(help_heading = "Maintenance", long)]
    gc_all: bool,

    /// Journal retention for journalctl --vacuum-time, in days
    #[arg(
        help_heading = "Maintenance",
        long,
        value_name = "DAYS",
        default_value_t = 7
    )]
    journal_days: u32,

    /// Deploy MCP host configs after the switch (default: report drift only)
    #[arg(help_heading = "Maintenance", long)]
    mcp_deploy: bool,

    /// Full-screen TUI (the default for a rebuild at a terminal; also --format explore); warns when it cannot open
    ///
    /// doas/run0 suspend the TUI for each entire privileged command, including the rebuild.
    #[arg(help_heading = "Output", long, short = 'E', conflicts_with_all = ["json", "accessible", "cli"])]
    tui: bool,

    /// Line output with a status bar at the bottom instead of the full-screen TUI (also --format human)
    #[arg(help_heading = "Output", long, conflicts_with = "json")]
    cli: bool,

    /// Accessible mode (Standard §18): linear append-only output, no spinners, no TUI redraws
    #[arg(
        help_heading = "Output",
        long,
        global = true,
        conflicts_with = "no_accessible"
    )]
    accessible: bool,

    /// Explicitly disable accessible mode, overriding `SPACECRAFT_A11Y` and environment hints
    #[arg(
        help_heading = "Output",
        long,
        global = true,
        conflicts_with = "accessible"
    )]
    no_accessible: bool,

    /// Skip desktop/terminal/Zellij notifications when waiting on sudo or SSH authorization
    #[arg(help_heading = "Output", long)]
    no_notify: bool,

    /// Force terminal protocols on (+name) or off (-name), comma-separated; beats `SPACECRAFT_TERM_PROTOCOLS`
    ///
    /// Names: keyboard, graphics, animation, clipboard, clipboard-rich, progress, pointer, all.
    /// preflight uses keyboard (the TUI), clipboard (`y` in the TUI) and progress (OSC 9;4).
    /// Never sends anything to an agent, CI or a pipe, whatever this says.
    #[arg(
        help_heading = "Output",
        long,
        global = true,
        value_name = "LIST",
        allow_hyphen_values = true
    )]
    term_protocols: Option<String>,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// AppImages: which have updates (asks Gear Lever)
    Appimage {
        #[command(subcommand)]
        action: AppimageCmd,
    },
    /// Disk space accounting
    Disk {
        #[command(subcommand)]
        action: DiskCmd,
    },
    /// The detached Flatpak update: progress now, or followed to the end
    Flatpak {
        #[command(subcommand)]
        action: FlatpakCmd,
    },
    /// Emit the JSON Schema of the command surface
    Schema,
    /// Emit a compact capability manifest
    Describe,
}

#[derive(Subcommand, Debug)]
enum FlatpakCmd {
    /// Whether an update is running, and how far it has got
    Status,
    /// Follow a running update to its end with a progress bar (off a terminal: wait, then report)
    Watch,
}

#[derive(Subcommand, Debug)]
enum AppimageCmd {
    /// List the AppImages with updates, and those Gear Lever does not manage
    Status,
}

#[derive(Subcommand, Debug)]
enum DiskCmd {
    /// Show free space on the real paths and what is reclaimable
    Report,
    /// Reclaim safe caches (dry-run unless --yes)
    Reclaim,
}

/// Parse the command line, answering a usage error in the caller's own mode.
///
/// clap's default prints its human text and exits 2, which leaves an agent with
/// prose and no hint (CLI Standard §1.8, agentic §3). Help and version still go
/// through clap untouched; every other failure becomes the same structured
/// `error` object every other failure uses, when the caller is a machine.
fn parse_cli() -> Result<Cli, std::process::ExitCode> {
    use clap::error::ErrorKind;
    let args: Vec<String> = std::env::args().collect();
    match Cli::try_parse_from(&args) {
        Ok(cli) => Ok(cli),
        Err(e) if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) => {
            e.exit()
        }
        Err(e) => {
            if !output::machine_requested(&args) {
                e.exit();
            }
            let rendered = e.to_string();
            let message = rendered
                .lines()
                .next()
                .unwrap_or("invalid command line")
                .trim_start_matches("error: ")
                .to_owned();
            let err = AppError::new("INVALID_ARGUMENT", Exit::Usage, message, "preflight")
                .with_hint("preflight schema --json  # every flag, subcommand and exit code");
            let obj = serde_json::json!({ "error": err });
            let _ = std::io::Write::write_all(
                &mut std::io::stderr().lock(),
                format!("{obj}\n").as_bytes(),
            );
            Err(std::process::ExitCode::from(Exit::Usage as u8))
        }
    }
}

fn main() -> std::process::ExitCode {
    let cli = match parse_cli() {
        Ok(cli) => cli,
        Err(code) => return code,
    };

    output::configure(output::Shape {
        fields: cli.fields.clone(),
        print0: cli.print0,
    });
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
    let accessible = if cli.accessible {
        Some(true)
    } else if cli.no_accessible {
        Some(false)
    } else {
        None
    };
    let out = Out::resolve(
        format,
        color,
        cli.verbose,
        cli.quiet,
        &UiRequest {
            tui: cli.tui,
            cli: cli.cli,
            default_tui: cli.command.is_none(),
            accessible,
            theme: cli.theme.clone(),
        },
    );

    let overrides = match term::overrides(cli.term_protocols.as_deref()) {
        Ok(o) => o,
        Err(e) => {
            let code = out.fail(
                &AppError::new("INVALID_ARGUMENT", Exit::Usage, e, "preflight").with_hint(
                    "preflight describe --json  # terminal_protocols lists the names; e.g. --term-protocols=-all,+progress",
                ),
            );
            return std::process::ExitCode::from(u8::try_from(code).unwrap_or(2));
        }
    };
    // Only the rebuild run draws the TUI, so only it probes for the keyboard
    // protocol. `schema` is static and never probes.
    if !matches!(cli.command, Some(Cmd::Schema)) {
        // Handlers first: the probe in `init` has the terminal raw.
        term::install_signal_handlers(
            out.attended,
            ui::quiesce_for_signal,
            ui::restore_after_signal,
        );
        let caps = term::init(out.attended, out.tui && cli.command.is_none(), overrides);
        if cli.verbose {
            out.say(Level::Info, &caps.summary());
        }
    }

    let code = match &cli.command {
        Some(Cmd::Schema) => cmd_schema(out),
        Some(Cmd::Describe) => cmd_describe(out),
        Some(Cmd::Flatpak { action }) => cmd_flatpak(out, matches!(action, FlatpakCmd::Watch)),
        Some(Cmd::Appimage {
            action: AppimageCmd::Status,
        }) => cmd_appimage_status(out),
        Some(Cmd::Disk { action }) => match action {
            DiskCmd::Report => cmd_disk_report(out),
            DiskCmd::Reclaim => cmd_disk_reclaim(out, cli.yes),
        },
        None => cmd_run(out, &cli),
    };

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "exit codes are 0..=125 by construction; the enum has no other values"
    )]
    std::process::ExitCode::from(code as u8)
}

/// The run's options as the flags select them.
fn options(cli: &Cli) -> steps::Options<'_> {
    steps::Options {
        dry: cli.dry,
        sync: !cli.no_sync,
        branch: cli.branch.as_deref(),
        no_update: cli.no_update,
        // "Update everything" has to include the pins `nix flake update`
        // cannot move, or it silently leaves the stalest things in the tree
        // behind -- exactly what a user reaching for --update-all wants gone.
        update_vendored: cli.update_vendored || cli.update_all,
        // The same for the AI tools outside Nix, which no rebuild reaches.
        update_ai_tools: cli.update_ai_tools || cli.update_all,
        // Both the metadata query and the actual AppImage update make network
        // requests, so a routine rebuild leaves them alone.  The dedicated
        // flag and --full-update retain the complete Gear Lever workflow.
        check_appimages: (cli.update_appimages || cli.update_all) && !cli.no_appimages,
        update_appimages: cli.update_appimages || (cli.update_all && !cli.no_appimages),
        no_commit: cli.no_commit,
        no_gc: cli.no_gc,
        trace: cli.trace,
        network_wait: !cli.no_network_wait,
        skills_only: cli.skills_only,
        resume: cli.resume,
        no_flatpak: cli.no_flatpak,
        update_flatpaks: (cli.update_flatpaks || cli.update_all || cli.detach_flatpak)
            && !cli.no_flatpak,
        detach_flatpak: cli.detach_flatpak,
        reclaim: cli.reclaim,
        repair_scratch: cli.repair_scratch,
        gc_all: cli.gc_all,
        journal_days: cli.journal_days,
        mcp_deploy: cli.mcp_deploy,
        notify: !cli.no_notify,
    }
}

fn cmd_run(out: Out, cli: &Cli) -> i32 {
    let (report, switch) = match steps::run(out, options(cli)) {
        Ok(done) => done,
        Err(refused) => {
            return out.fail(
                &AppError::new(refused.code, refused.exit, refused.message, "preflight")
                    .with_hint(refused.hint),
            );
        }
    };

    let human = String::new(); // the sequence narrates on stderr as it goes
    out.emit("preflight", &report, cli.dry, &human);

    match switch_failure(switch) {
        None => Exit::Success as i32,
        Some(err) => out.fail(&err),
    }
}

/// The structured error a switch outcome maps to, `None` for success. A
/// failed build is the switch's failure; a build that finished but was never
/// authorized is `AUTHORIZATION_NEEDED`, finished by `preflight --resume`.
fn switch_failure(switch: steps::Switch) -> Option<AppError> {
    match switch {
        steps::Switch::Done => None,
        steps::Switch::Failed => Some(
            AppError::new(
                "REBUILD_FAILED",
                Exit::Failure,
                "nixos-rebuild did not complete",
                "preflight",
            )
            .with_hint("preflight --trace   # re-run with --show-trace --verbose"),
        ),
        steps::Switch::NotAuthorized => Some(
            AppError::new(
                "AUTHORIZATION_NEEDED",
                Exit::Permission,
                "the build finished but the switch was not authorized",
                "preflight",
            )
            .with_hint("preflight --resume"),
        ),
        steps::Switch::DownloadsFailed => Some(
            AppError::new(
                "DOWNLOADS_FAILED",
                Exit::Failure,
                "the system build could not download its sources",
                "preflight",
            )
            .with_hint(
                "preflight --no-update   # check the network, then retry; finished downloads are kept",
            ),
        ),
    }
}

/// What `preflight flatpak status|watch` report.
#[derive(Debug, serde::Serialize)]
struct FlatpakStatus {
    running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pid: Option<u32>,
    log: String,
    progress: progress::FlatpakProgress,
}

fn flatpak_status(log: &std::path::Path) -> FlatpakStatus {
    let pid = progress::running_update();
    FlatpakStatus {
        running: pid.is_some(),
        pid,
        log: log.display().to_string(),
        progress: progress::read_tail(log)
            .map(|t| progress::parse(&t))
            .unwrap_or_default(),
    }
}

fn cmd_flatpak(out: Out, watch: bool) -> i32 {
    let log = steps::flatpak_log();
    let command = if watch {
        "preflight flatpak watch"
    } else {
        "preflight flatpak status"
    };
    if watch && progress::running_update().is_some() {
        progress::note(
            out,
            "following the Flatpak update — Ctrl-C stops following; the update keeps running",
        );
        progress::watch_flatpak(out, &log, &mut || progress::running_update().is_some());
    }
    let st = flatpak_status(&log);
    let p = &st.progress;
    let state = if st.running {
        match (p.percent, p.op, p.ops) {
            (Some(pct), Some(a), Some(b)) => format!("running — operation {a}/{b}, {pct}% overall"),
            (Some(pct), _, _) => format!("running — {pct}%"),
            _ => "running".to_owned(),
        }
    } else {
        "not running".to_owned()
    };
    let human = format!(
        "  flatpak update: {state}\n  last line:      {}\n  log:            {}\n",
        p.line.as_deref().unwrap_or("(no run recorded)"),
        st.log
    );
    out.emit(command, &st, false, &human);
    Exit::Success as i32
}

fn cmd_appimage_status(out: Out) -> i32 {
    const COMMAND: &str = "preflight appimage status";
    if !appimages::gear_lever_installed() {
        return out.fail(
            &AppError::new(
                "NO_GEAR_LEVER",
                Exit::NotFound,
                "Gear Lever is not installed, and it is what checks AppImages",
                COMMAND,
            )
            .with_hint(format!("flatpak install flathub {}", appimages::GEAR_LEVER)),
        );
    }
    match progress::spin(out, "checking AppImages for updates", appimages::check) {
        Ok(rep) => {
            let mut human = format!("  managed by Gear Lever: {}\n", rep.managed);
            if rep.updates.is_empty() {
                human.push_str("  updates:               none\n");
            }
            for u in &rep.updates {
                let running = if u.running == Some(true) {
                    "  (running)"
                } else {
                    ""
                };
                let _ = writeln!(
                    human,
                    "  update:    {}  {}{running}",
                    u.name,
                    u.current_version.as_deref().unwrap_or("?")
                );
            }
            for u in &rep.unmanaged {
                let _ = writeln!(
                    human,
                    "  unmanaged: {}  {}",
                    u.path,
                    u.update_info
                        .as_deref()
                        .unwrap_or("(no update information)")
                );
            }
            if !rep.updates.is_empty() {
                let _ = writeln!(human, "  apply:     {}", appimages::update_command());
            }
            out.emit(COMMAND, &rep, false, &human);
            Exit::Success as i32
        }
        Err(e) => out.fail(
            &AppError::new("APPIMAGE_CHECK_FAILED", Exit::Failure, e, COMMAND).with_hint(format!(
                "flatpak run {} --list-updates",
                appimages::GEAR_LEVER
            )),
        ),
    }
}

fn cmd_disk_report(out: Out) -> i32 {
    let mut r = disk::measure();
    r.reclaimable_bytes = disk::reclaimable();
    if r.mounts.is_empty() {
        return out.fail(
            &AppError::new(
                "NO_MOUNTS",
                Exit::NotFound,
                "none of the watched paths exist",
                "preflight disk report",
            )
            .with_hint("df -h /nix   # confirm the partition layout"),
        );
    }
    let human = disk::render(&r, "disk");
    out.emit("preflight disk report", &r, false, &human);
    Exit::Success as i32
}

fn cmd_disk_reclaim(out: Out, yes: bool) -> i32 {
    if !yes {
        let mut r = disk::measure();
        r.reclaimable_bytes = disk::reclaimable();
        let human = format!(
            "{}\n  dry run — nothing deleted. Re-run with --yes to reclaim.\n",
            disk::render(&r, "disk")
        );
        out.emit("preflight disk reclaim", &r, true, &human);
        return Exit::Success as i32;
    }
    match disk::reclaim() {
        Ok(got) => {
            let human = format!("  freed {}\n", disk::human(got.freed_bytes));
            out.say(
                Level::Ok,
                &format!("reclaimed {}", disk::human(got.freed_bytes)),
            );
            out.emit("preflight disk reclaim", &got, false, &human);
            Exit::Success as i32
        }
        Err(e) => out.fail(
            &AppError::new(
                "RECLAIM_FAILED",
                Exit::Failure,
                e.to_string(),
                "preflight disk reclaim",
            )
            .with_hint("vacuum list   # inspect the candidates by hand"),
        ),
    }
}

fn cmd_schema(out: Out) -> i32 {
    // Hand-written rather than derived: `schemars` would add a dependency and a
    // derive on every options struct to describe a surface this small, and the
    // exit-code table below has no derive source at all.
    let schema = serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "preflight",
        "description": concat!(env!("STEELBORE_OS_NAME"), " rebuild orchestrator"),
        "commands": {
            "preflight": {
                "description": "Run the rebuild sequence",
                "flags": {
                    "--dry": "dry-build; make no changes (the git sync fetches and reports what it would do, but does not move the checkout)",
                    "--no-sync": "build the checkout as it is; skip git fetch and the fast-forward",
                    "--branch": "switch to origin's <NAME> before building (testing a PR); conflicts with --no-sync",
                    "--no-update": "skip nix flake update; alias --no-upgrade",
                    "--update-all": "update everything: every flake input (a full run always bumps them all) plus --update-vendored, --update-ai-tools, --update-appimages and --update-flatpaks (the last two unless explicitly skipped); conflicts with --no-update and --skills-only; aliases --full-update, --full-upgrade, --upgrade-all",
                    "--update-vendored": "run update-vendored (nix run .#update-vendored, pkgs/update-vendored) before the switch (--check under --dry); conflicts with --skills-only; alias --upgrade-vendored",
                    "--update-appimages": "after the switch, whether or not it succeeded, query Gear Lever and apply AppImage updates (flatpak run it.mijorus.gearlever --update --all --yes; running apps are skipped); listed only under --dry; killed after 1800 s; implied by --update-all unless --no-appimages; conflicts with --skills-only and --no-appimages; alias --upgrade-appimages",
                    "--no-appimages": "skip AppImage work implied by --update-all",
                    "--update-ai-tools": "after the switch, run each installed out-of-band AI tool's own updater (`preflight describe` lists them); skipped if not installed or Nix-managed, listed only under --dry, killed after 1800 s; conflicts with --skills-only; alias --upgrade-ai-tools",
                    "--no-commit": "leave the bumps uncommitted; by default, after a successful switch on origin's default branch, the paths this run bumped (flake.lock, the vendored pins, and .github/skills/ re-synced by pkgs/sync-skills when construct moved) are committed with a plain `git commit` (the user's signing config) on a new local chore/deps-bump-<date> branch, never pushed, and the checkout switches back; on another branch, under --dry or after a failed switch they are left uncommitted",
                    "--resume": "finish a run stopped at the switch's password prompt: switch the already-built system and commit the bumps the stopped run recorded; behaves as --no-sync --no-update, keeping GC/journal unless --no-gc, and skips the out-of-band AI-tool and AppImage updates; conflicts with --dry, --branch, --update-all, --update-vendored, --update-ai-tools, --skills-only and --update-appimages; a Flatpak update the stopped run asked for starts after the switch",
                    "--no-gc": "skip garbage collection and journal vacuum",
                    "--trace": "pass --show-trace --verbose to nixos-rebuild",
                    "--skills-only": "bump construct only; skip GC, mirror, mcpctl probe",
                    "--update-flatpaks": "after a successful switch, start the detached Flatpak update; implied by --update-all; without --detach-flatpak a live (terminal, non-agent) run follows it with a progress bar; alias --upgrade-flatpaks",
                    "--no-flatpak": "skip Flatpak work implied by --update-all",
                    "--detach-flatpak": "start a requested Flatpak update and return; it implies --update-flatpaks; without it a live (terminal, non-agent) run follows the update to its end with a progress bar, and Ctrl-C stops following without stopping the update; conflicts with --no-flatpak",
                    "--reclaim": "reclaim safe caches before the switch",
                    "--no-network-wait": "carry on when cache.nixos.org is unreachable; by default the run pauses before the git sync and update checks, before the build and before each download retry, probing every 5 s, because the lookups fail offline and nix started offline drops the binary cache and builds everything from source; after 30 minutes it gives up (NETWORK_UNREACHABLE before the checks, DOWNLOADS_FAILED at the build)",
                    "--repair-scratch": "before the switch, /mnt/nix-tmp (the build scratch, a loop image on a removable drive) is checked: read-only, or a loop over an image that no longer exists, stops the run before nixos-rebuild with the fix command; this flag runs `systemctl restart nix-tmp-loop.service` instead and re-checks (the system-disk fallback is fine). While nixos-rebuild runs, the scratch is re-checked every 2 s, and a mounted scratch that breaks or disappears stops the build (SIGINT, then SIGTERM, then kill) with the reason",
                    "--gc-all": "nix-collect-garbage -d; deletes every old generation",
                    "--journal-days": "journalctl --vacuum-time, in days (default 7)",
                    "--mcp-deploy": "run mcpctl deploy --yes after the switch; blocked hosts are warned about individually",
                    "--tui": "full-screen TUI, the default for a rebuild run by a human at an interactive terminal; the flag (alias -E / --format explore) only adds a warning when it cannot open; task checklist with completion ticks, overall progress bar, and scrollable live output; suspends for interactive sudo/SSH prompts and for the full duration of doas/run0 privileged commands, including the rebuild; on exit it prints a task summary, and the last log lines when a step failed",
                    "--cli": "line output with a persistent bottom status bar instead of the TUI (alias --format human); conflicts with --tui and --json",
                    "--accessible": "Standard §18 accessible mode: append-only linear output, no spinners, no TUI redraws (also SPACECRAFT_A11Y=1)",
                    "--no-accessible": "explicitly disable accessible mode, overriding SPACECRAFT_A11Y and environment hints",
                    "--theme": "theme slug (Standard §11.6): flag > per-user theme.toml > SPACECRAFT_THEME > /etc/steelbore/theme.toml > steelbore; NO_COLOR gives steelbore-mono, accessible mode the -high-contrast sibling, `cvd = true` in a declaration the -cvd sibling; unknown slugs fall through; reported under --verbose",
                    "--format": "human, json (default structured), jsonl (one record per line), yaml, csv, or explore (the TUI); JSON is the default off a terminal, under AI_AGENT/AGENT/CI",
                    "--fields": "comma-separated field names; trim the payload to them (records inside arrays, or the object's own keys)",
                    "--print0": "NUL instead of newline between jsonl records and human lines (alias -0), for xargs -0",
                    "--absolute-time": "accepted for CLI Standard parity: preflight renders no relative times, and every machine timestamp is ISO 8601 UTC with Z",
                    "--yes": "skip confirmation and apply (disk reclaim only deletes with it; alias --force)",
                    "--no-notify": "disable out-of-band notifications (D-Bus, terminal bell/OSC, Zellij tab/pane badge) when waiting on sudo or SSH authorization",
                    "--term-protocols": "comma-separated +name / -name terminal protocol overrides (keyboard, graphics, animation, clipboard, clipboard-rich, progress, pointer, all); beats SPACECRAFT_TERM_PROTOCOLS; never enables output to an agent, CI or a pipe. In the TUI, `y` copies the selected task (Tasks focus) or the log (Output focus) with OSC 52"
                }
            },
            "preflight flatpak status": { "description": "Whether a Flatpak update is running, and its progress parsed from ~/.local/state/flatpak-update.log: op/ops, op_percent, percent (each operation an equal share), rate, line" },
            "preflight flatpak watch": { "description": "Follow a running Flatpak update to its end (progress bar at a terminal; otherwise block, then emit the final status)" },
            "preflight appimage status": { "description": "AppImages with updates (Gear Lever's --list-updates --json, schema 1) and AppImages in ~/Applications or ~/AppImages it does not manage, with their embedded update information" },
            "preflight disk report": { "description": "Free space and reclaimable bytes" },
            "preflight disk reclaim": { "description": "Reclaim safe caches; --yes (or --force) to apply, a dry run without it" },
            "preflight schema": { "description": "This document" },
            "preflight describe": { "description": "Capability manifest" }
        },
        "exit_codes": {
            "0": "success",
            "1": "general failure (the switch did not complete: REBUILD_FAILED, or DOWNLOADS_FAILED when only the build's downloads failed after three retries, or the network stayed away for 30 minutes; NETWORK_UNREACHABLE when it stayed away before the update checks; or the git sync could not run: FETCH_FAILED, SWITCH_FAILED, NOT_A_CHECKOUT)",
            "2": "usage error",
            "3": "resource not found (no watched mount exists; NO_SUCH_BRANCH for --branch; NO_PRIVILEGE_TOOL when no selected helper is installed; NOTHING_TO_RESUME when --resume has no stopped run)",
            "4": "permission denied (AUTHENTICATION_FAILED at startup; AUTHORIZATION_NEEDED when the build finished but the switch was not authorized)",
            "5": "conflict: the git sync refused to move the checkout (DIRTY_TREE, BRANCH_IN_WORKTREE, NO_UPSTREAM, LOCK_CONFLICT, NOT_FAST_FORWARD; RESUME_STALE when --resume finds the checkout moved); nothing was built"
        },
        "safe_categories": disk::SAFE_CATEGORIES,
        "privilege_authentication": {
            "environment": auth::TOOL_ENV,
            "values": ["auto", "sudo", "doas", "run0"],
            "default": "auto",
            "automatic_order": ["sudo", "doas", "run0"],
            "timing": "before git sync, updates, and the TUI; skipped for dry builds and subcommands",
            "expiry": "system policy; no background refresh"
        },
        "low_water_bytes": disk::LOW_WATER_BYTES,
        "terminal_protocols": {
            "environment": term::ENV,
            "flag": "--term-protocols",
            "names": term::Protocol::ALL.iter().map(|p| p.name()).collect::<Vec<_>>(),
            "used": ["keyboard", "clipboard", "progress"],
            "precedence": "flag over environment over detection; the agent/CI/non-TTY gate always wins"
        }
    });
    let human = format!("{schema:#}\n");
    out.emit("preflight schema", &schema, false, &human);
    Exit::Success as i32
}

fn cmd_describe(out: Out) -> i32 {
    let manifest = serde_json::json!({
        "tool": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "summary": ABOUT,
        "host": steps::HOST,
        "flake_dir": steps::FLAKE_DIR,
        "maintainer": output::MAINTAINER,
        "website": output::WEBSITE,
        "capabilities": [
            "git-sync",
            "deps-commit",
            "rebuild-orchestration",
            "flatpak-progress",
            "appimage-updates",
            "disk-report",
            "disk-reclaim",
            "tui-mode",
            "auth-notifications",
            "startup-authentication",
            "accessible-mode",
            "terminal-protocols",
        ],
        "terminal_protocols": term::caps(),
        "external_tools": external_tools(),
        "privilege_tools": ["sudo", "doas", "run0"],
        "privilege_tool_environment": auth::TOOL_ENV,
        "ai_tools": ai_tools::TOOLS.iter().map(ai_tools::Tool::command_line).collect::<Vec<_>>(),
    });
    let human = format!("{manifest:#}\n");
    out.emit("preflight describe", &manifest, false, &human);
    Exit::Success as i32
}

/// Every program preflight runs, the AI tools' updaters included.
fn external_tools() -> Vec<&'static str> {
    let mut tools = vec![
        "nixos-rebuild",
        "nix",
        "sudo",
        "doas",
        "run0",
        "rsync",
        "vacuum",
        "gitway-add",
        "mcpctl",
        "flatpak",
        "nu",
        "git",
    ];
    for t in ai_tools::TOOLS {
        if !tools.contains(&t.program) {
            tools.push(t.program);
        }
    }
    tools
}

/// The flag surface, for the TUI's help panel (`help::flags`).
pub(crate) fn cli_command() -> clap::Command {
    use clap::CommandFactory;
    Cli::command()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_flag_surface_is_well_formed() {
        // Catches clashing names, dangling `conflicts_with` targets and the
        // like at test time instead of at a user's first invocation.
        Cli::command().debug_assert();
    }

    #[test]
    fn the_help_examples_show_every_flag() {
        // The Options list is generated, so it can never miss a flag; the
        // EXAMPLES block is written by hand, so this keeps it complete.
        let cmd = Cli::command();
        let after = cmd
            .get_after_help()
            .map(ToString::to_string)
            .unwrap_or_default();
        // Only EXAMPLES counts: a flag named in ENVIRONMENT has no example.
        let help = after.split("ENVIRONMENT:").next().unwrap_or_default();
        let missing: Vec<String> = cmd
            .get_arguments()
            .filter(|a| !a.is_hide_set())
            .flat_map(|a| {
                a.get_long()
                    .into_iter()
                    .chain(a.get_visible_aliases().unwrap_or_default())
                    .map(|l| format!("--{l}"))
                    .collect::<Vec<_>>()
            })
            .filter(|f| f != "--help" && f != "--version")
            .filter(|f| {
                !help
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                    .any(|w| w == f)
            })
            .collect();
        assert!(missing.is_empty(), "missing from EXAMPLES: {missing:?}");
    }

    #[test]
    fn full_update_is_an_alias_for_update_all() {
        let cli = Cli::try_parse_from(["preflight", "--full-update"]);
        assert!(cli.is_ok_and(|c| c.update_all));
    }

    #[test]
    fn upgrade_spellings_are_aliases_of_the_update_flags() {
        for flag in ["--full-upgrade", "--upgrade-all"] {
            let cli = Cli::try_parse_from(["preflight", flag]);
            assert!(cli.is_ok_and(|c| c.update_all), "{flag}");
        }
        let cli = Cli::try_parse_from([
            "preflight",
            "--upgrade-vendored",
            "--upgrade-ai-tools",
            "--upgrade-appimages",
            "--upgrade-flatpaks",
        ]);
        assert!(cli.is_ok_and(|c| c.update_vendored
            && c.update_ai_tools
            && c.update_appimages
            && c.update_flatpaks));
        let cli = Cli::try_parse_from(["preflight", "--no-upgrade"]);
        assert!(cli.is_ok_and(|c| c.no_update));
        assert!(Cli::try_parse_from(["preflight", "--full-upgrade", "--no-upgrade"]).is_err());
    }

    #[test]
    fn planned_tasks_list_each_step_where_it_runs() {
        let names = |args: &[&str]| -> Vec<&'static str> {
            let cli = Cli::try_parse_from(args).expect("valid flags");
            ui::planned_tasks(options(&cli))
                .into_iter()
                .map(|t| t.name)
                .collect()
        };
        let full = names(&["preflight", "--full-update"]);
        // Every task must be planned at all, or two missing ones would
        // compare equal (None == None) and pass.
        let at = |n: &str| {
            full.iter()
                .position(|t| *t == n)
                .unwrap_or_else(|| panic!("{n} is not planned for --full-update"))
        };
        assert_eq!(at("github-token") + 1, at("flake-update"));
        assert_eq!(at("update-vendored") + 1, at("vendored-pins"));
        // --dry runs the update as a report only; it changes no pin files.
        let dry = names(&["preflight", "--full-update", "--dry"]);
        assert!(!dry.contains(&"vendored-pins"));
        assert!(!names(&["preflight", "--no-update"]).contains(&"github-token"));
    }

    #[test]
    fn full_update_implies_every_extra_update_step() {
        let cli = Cli::try_parse_from(["preflight", "--full-update"]);
        assert!(cli.is_ok_and(|c| {
            let o = options(&c);
            o.update_vendored && o.update_ai_tools && o.update_appimages && o.update_flatpaks
        }));
    }

    #[test]
    fn update_ai_tools_alone_leaves_the_vendored_pins() {
        let cli = Cli::try_parse_from(["preflight", "--update-ai-tools"]);
        assert!(cli.is_ok_and(|c| {
            let o = options(&c);
            o.update_ai_tools && !o.update_vendored
        }));
    }

    #[test]
    fn a_plain_run_updates_no_ai_tools() {
        let cli = Cli::try_parse_from(["preflight"]);
        assert!(cli.is_ok_and(|c| !options(&c).update_ai_tools));
    }

    #[test]
    fn update_ai_tools_conflicts_with_skills_only() {
        assert!(Cli::try_parse_from(["preflight", "--update-ai-tools", "--skills-only"]).is_err());
    }

    #[test]
    fn a_plain_run_syncs_and_no_sync_turns_it_off() {
        let on = Cli::try_parse_from(["preflight"]);
        assert!(on.is_ok_and(|c| options(&c).sync));
        let off = Cli::try_parse_from(["preflight", "--no-sync"]);
        assert!(off.is_ok_and(|c| !options(&c).sync));
    }

    #[test]
    fn branch_conflicts_with_no_sync_and_rejects_flag_lookalikes() {
        assert!(Cli::try_parse_from(["preflight", "--branch", "x", "--no-sync"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--branch=-f"]).is_err());
        let ok = Cli::try_parse_from(["preflight", "-b", "origin/claude/x"]);
        assert!(ok.is_ok_and(|c| c.branch.as_deref() == Some("claude/x")));
    }

    #[test]
    fn flatpaks_are_opt_in_and_detach_requests_an_update() {
        assert!(Cli::try_parse_from(["preflight"]).is_ok_and(|c| {
            let o = options(&c);
            !o.update_flatpaks && !o.detach_flatpak
        }));
        assert!(Cli::try_parse_from(["preflight", "--update-flatpaks"])
            .is_ok_and(|c| options(&c).update_flatpaks));
        assert!(
            Cli::try_parse_from(["preflight", "--detach-flatpak"]).is_ok_and(|c| {
                let o = options(&c);
                o.update_flatpaks && o.detach_flatpak
            })
        );
        assert!(Cli::try_parse_from(["preflight", "--detach-flatpak", "--no-flatpak"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--update-flatpaks", "--no-flatpak"]).is_err());
    }

    #[test]
    fn appimages_are_opt_in_and_updated_on_request() {
        assert!(Cli::try_parse_from(["preflight"]).is_ok_and(|c| {
            let o = options(&c);
            !o.check_appimages && !o.update_appimages
        }));
        assert!(
            Cli::try_parse_from(["preflight", "--update-appimages"]).is_ok_and(|c| {
                let o = options(&c);
                o.check_appimages && o.update_appimages
            })
        );
        assert!(Cli::try_parse_from(["preflight", "--full-update"])
            .is_ok_and(|c| options(&c).update_appimages));
        assert!(
            Cli::try_parse_from(["preflight", "--full-update", "--no-appimages"]).is_ok_and(|c| {
                let o = options(&c);
                !o.check_appimages && !o.update_appimages
            })
        );
        for other in ["--no-appimages", "--skills-only"] {
            assert!(Cli::try_parse_from(["preflight", "--update-appimages", other]).is_err());
        }
    }

    #[test]
    fn bumps_are_committed_unless_no_commit() {
        assert!(Cli::try_parse_from(["preflight"]).is_ok_and(|c| !options(&c).no_commit));
        assert!(
            Cli::try_parse_from(["preflight", "--no-commit"]).is_ok_and(|c| options(&c).no_commit)
        );
    }

    #[test]
    fn resume_parses_and_rejects_what_it_cannot_combine() {
        assert!(Cli::try_parse_from(["preflight", "--resume"]).is_ok_and(|c| options(&c).resume));
        assert!(Cli::try_parse_from(["preflight", "--resume", "--dry"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--resume", "--branch", "x"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--resume", "--update-vendored"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--resume", "--update-appimages"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--resume", "--update-ai-tools"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--resume", "--skills-only"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--resume", "--update-all"]).is_err());
    }

    #[test]
    fn switch_outcome_maps_to_the_documented_exit_codes() {
        assert!(switch_failure(steps::Switch::Done).is_none());
        let failed = switch_failure(steps::Switch::Failed).unwrap();
        assert_eq!(failed.code, "REBUILD_FAILED");
        assert_eq!(failed.exit_code, Exit::Failure as i32);
        let not_authorized = switch_failure(steps::Switch::NotAuthorized).unwrap();
        assert_eq!(not_authorized.code, "AUTHORIZATION_NEEDED");
        assert_eq!(not_authorized.exit_code, Exit::Permission as i32);
        assert_eq!(not_authorized.hint.as_deref(), Some("preflight --resume"));
        let downloads = switch_failure(steps::Switch::DownloadsFailed).unwrap();
        assert_eq!(downloads.code, "DOWNLOADS_FAILED");
        assert_eq!(downloads.exit_code, Exit::Failure as i32);
    }

    #[test]
    fn full_update_keeps_the_update_all_conflicts() {
        // An alias is the same argument, so it must refuse the same company.
        for other in ["--no-update", "--skills-only"] {
            assert!(
                Cli::try_parse_from(["preflight", "--full-update", other]).is_err(),
                "--full-update must conflict with {other}"
            );
        }
    }

    #[test]
    fn tui_and_accessible_and_no_notify_flags_parse() {
        let tui = Cli::try_parse_from(["preflight", "--tui"]);
        assert!(tui.is_ok_and(|c| c.tui));
        let short = Cli::try_parse_from(["preflight", "-E"]);
        assert!(short.is_ok_and(|c| c.tui));
        assert!(Cli::try_parse_from(["preflight", "--tui", "--json"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--tui", "--accessible"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--cli"]).is_ok_and(|c| c.cli));
        assert!(Cli::try_parse_from(["preflight", "--tui", "--cli"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--cli", "--json"]).is_err());
        assert!(Cli::try_parse_from(["preflight", "--accessible", "--no-accessible"]).is_err());
        let nn = Cli::try_parse_from(["preflight", "--no-notify"]);
        assert!(nn.is_ok_and(|c| !options(&c).notify));
    }

    #[test]
    fn a11y_precedence_honours_flag_over_env_over_hint() {
        use output::{resolve_a11y, A11ySource};
        assert_eq!(
            resolve_a11y(Some(false), Some(true), true),
            (false, A11ySource::Flag)
        );
        assert_eq!(
            resolve_a11y(Some(true), Some(false), false),
            (true, A11ySource::Flag)
        );
        assert_eq!(
            resolve_a11y(None, Some(false), true),
            (false, A11ySource::Env)
        );
        assert_eq!(resolve_a11y(None, None, true), (true, A11ySource::Hint));
        assert_eq!(
            resolve_a11y(None, None, false),
            (false, A11ySource::Default)
        );
    }
}
