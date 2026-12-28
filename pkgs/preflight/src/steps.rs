// SPDX-License-Identifier: GPL-3.0-or-later
//
// The rebuild sequence itself.
//
// This is a port of the Nushell `def rebuild` in users/mj/shell.nix and of
// scripts/rebuild-classic.sh, and it inherits their hard-won details rather than
// reinventing them. Where a step looks arbitrary, the comment says which
// incident put it there -- those notes are the actual value of this file and
// should travel with any future edit.
//
// Design note (Standard §3.2): deliberately serial. Every step here is either a
// subprocess that saturates the machine on its own (`nixos-rebuild`, garbage
// collection) or is ordered by a real dependency -- the flake must be updated
// before the switch, the switch must succeed before /etc/nixos is mirrored.
// The one genuinely independent tail, the Flatpak update, is not run
// concurrently but DETACHED, for the reason recorded in `flatpak_start`; at a
// terminal the run then follows it to the end (`flatpak_finish`).
// Threading anything else would add contention and failure modes to a process
// whose wall time is dominated by a single external build.

use std::fmt::Write as _;
use std::fs::File;
use std::io::IsTerminal as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::ai_tools;
use crate::appimages;
use crate::auth::Privilege;
use crate::deps_commit;
use crate::disk;
use crate::git_sync;
use crate::net;
use crate::output::{Level, Out};
use crate::progress;
use crate::scratch;
use crate::sources;

/// Where the flake lives and what host it builds.
pub const FLAKE_DIR: &str = "/spacecraft-software/bravais";
pub const HOST: &str = "steelbore-thinkpad";

/// Seconds a build may print nothing before Nix kills it (`max-silent-time`).
/// Every real compile in the closure prints well inside this; a hung
/// download prints nothing at all.
const MAX_SILENT_TIME: &str = "1800";

/// The input `--skills-only` bumps.
///
/// Skills come from `construct` and nothing else, so bumping the other inputs
/// would drag unrelated rebuild work into an edit that touched a Markdown
/// file. A full run names no input at all: a bare `nix flake update` bumps
/// every one, so an input added to `flake.nix` is tracked without an edit
/// here.
const SKILLS_INPUT: &str = "construct";

/// How long before the vendored-binary pins are worth re-checking.
///
/// These are `version` + `hash` pairs that `nix flake update` cannot move, so
/// nothing in a rebuild will ever tell you they are stale. Thirty days is a
/// nag interval, not a correctness requirement.
const VENDORED_NAG_DAYS: u64 = 30;

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Ok,
    Skipped,
    Failed,
}

/// What became of the switch. The caller maps each to a distinct exit code:
/// `Done` is success, `Failed` is `REBUILD_FAILED`, and `NotAuthorized` —
/// the build finished but the switch's password prompt went unanswered — is
/// `AUTHORIZATION_NEEDED`, finished by `preflight --resume`. `DownloadsFailed`
/// — the build failed only on downloads, and still did after its retries —
/// is `DOWNLOADS_FAILED`: a network problem, not a broken configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    Done,
    Failed,
    NotAuthorized,
    DownloadsFailed,
}

/// How many times a system build whose only failures are downloads is run
/// again, and the pause before each attempt (seconds).
const DOWNLOAD_RETRY_PAUSES: [u64; 3] = [30, 60, 120];

/// Where the system's downloaded sources are kept as GC roots.
fn sources_dir() -> PathBuf {
    home().join(".local/state/preflight-sources")
}

#[derive(Debug, Serialize)]
pub struct StepReport {
    pub name: &'static str,
    pub outcome: Outcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RunReport {
    pub host: &'static str,
    pub dry_run: bool,
    pub steps: Vec<StepReport>,
    pub disk_before: disk::Report,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disk_after: Option<disk::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reclaimed: Option<disk::Reclaimed>,
}

/// Everything the caller can turn off.
///
/// A flat set of independent switches is exactly what a CLI flag surface is.
/// Clippy suggests a state machine or two-variant enums; both would obscure the
/// one property that matters here -- that these toggles are orthogonal.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the CLI flag surface one-to-one; the suggested remedies hide that the flags are independent"
)]
#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    pub dry: bool,
    /// Bring the checkout up to date with origin first (`git_sync`). Off
    /// under `--no-sync`, which builds the tree exactly as it is.
    pub sync: bool,
    /// `--branch`: switch to this branch before building (testing a PR).
    pub branch: Option<&'a str>,
    pub no_update: bool,
    /// Run `update-vendored` (pkgs/update-vendored) before the switch, bumping the
    /// `version` + `hash` pins that no flake update can move.
    pub update_vendored: bool,
    /// Run each out-of-band AI tool's own updater after the switch
    /// (`ai_tools::TOOLS`); nothing else in a rebuild reaches them.
    pub update_ai_tools: bool,
    /// Ask Gear Lever which AppImages have updates, after the switch.
    /// Enabled by `--update-appimages` or `--full-update`.
    pub check_appimages: bool,
    /// Apply those updates too (`--update-appimages`).
    pub update_appimages: bool,
    /// Leave the bumps uncommitted instead of committing them on a
    /// `chore/deps-bump-<date>` branch (`deps_commit`).
    pub no_commit: bool,
    pub no_gc: bool,
    pub trace: bool,
    pub skills_only: bool,
    /// Finish a run stopped at the switch's password prompt: behave as
    /// `--no-sync --no-update`, restore the recorded bumps, then authorize and
    /// switch the already-built system.
    pub resume: bool,
    /// Start a Flatpak update after a successful switch.  Routine rebuilds do
    /// not query or update Flatpaks; this is selected by
    /// `--update-flatpaks`, `--detach-flatpak`, or `--full-update`.
    pub update_flatpaks: bool,
    pub no_flatpak: bool,
    /// Start the Flatpak update and return, instead of following it to the
    /// end at a terminal. Implied whenever the run is not live.
    pub detach_flatpak: bool,
    pub reclaim: bool,
    /// Restart `nix-tmp-loop.service` when the build scratch is unusable,
    /// instead of only stopping before the switch (`scratch`).
    pub repair_scratch: bool,
    /// Pause before the system build while the binary cache is unreachable
    /// (`net`); off under `--no-network-wait`.
    pub network_wait: bool,
    /// Collect EVERY old generation (`nix-collect-garbage -d`) rather than
    /// keeping a week. Frees far more; costs the ability to roll back.
    pub gc_all: bool,
    /// Journal retention passed to `journalctl --vacuum-time`.
    pub journal_days: u32,
    /// Deploy MCP host configs after the switch instead of only reporting
    /// drift. Opt-in; see `mcpctl` for why this is not the default.
    pub mcp_deploy: bool,
    /// Start notifications when an authorization command waits on the user.
    /// Off under `--no-notify`.
    pub notify: bool,
}

struct Runner {
    out: Out,
    /// Selected once, before any updates. Dry builds run without escalation.
    privilege: Option<Privilege>,
    notify: bool,
    steps: Vec<StepReport>,
    /// The detached Flatpak update, once started, and its log.
    flatpak: Option<(Child, PathBuf)>,
    /// What this run bumped, for the deps commit.
    bumps: deps_commit::Bumps,
    /// Under `--resume`, the system the stopped run built.
    resume_system: Option<String>,
    /// The system this run built, once built: its downloads are kept.
    built_system: Option<String>,
    /// Garbage collection waits for a successful switch (the usual case),
    /// rather than running before the build.
    gc_deferred: bool,
}

impl Runner {
    /// Authenticate while the real terminal is available, before costly work.
    fn authenticate(&mut self) -> Result<(), git_sync::Refusal> {
        if let Some(helper) = self.privilege {
            let mut cmd = helper.authenticate(std::io::stdin().is_terminal());
            cmd.stdout(std::io::stderr());
            if !self.run("authenticate", &mut cmd) {
                return Err(git_sync::Refusal {
                    code: "AUTHENTICATION_FAILED",
                    exit: crate::output::Exit::Permission,
                    message: format!("{} startup authentication failed", helper.name()),
                    hint: format!("env {}={} preflight", crate::auth::TOOL_ENV, helper.name()),
                });
            }
        }
        Ok(())
    }

    fn privileged(&self, program: &str) -> Command {
        self.privilege
            .map_or_else(|| Command::new(program), |helper| helper.command(program))
    }

    fn rebuild_command(&self, dry: bool, trace: bool) -> Command {
        let mut cmd = self.privileged("nixos-rebuild");
        cmd.arg(if dry { "dry-build" } else { "switch" })
            .args(["--flake", &format!(".#{HOST}")])
            // nixos-rebuild-ng rejects nix's --no-warn-dirty passthrough.
            .args(["--option", "warn-dirty", "false"])
            // Kill a build that prints nothing for this long: a fetcher stuck
            // on a stalled download (no read timeout) otherwise holds the
            // switch open indefinitely (2026-12-03, margo's cargo vendor).
            .args(["--option", "max-silent-time", MAX_SILENT_TIME])
            .current_dir(FLAKE_DIR);
        if trace {
            cmd.args(["--show-trace", "--verbose"]);
        }
        cmd
    }

    /// The privileged switch, bound to the system this run built: with
    /// `--store-path`, nixos-rebuild neither evaluates nor builds, so the
    /// password buys a switch of exactly the closure `nixos-build` produced,
    /// not whatever the user-writable checkout evaluates to by then.
    fn switch_command(&self, system: &str, trace: bool) -> Command {
        let mut cmd = self.privileged("nixos-rebuild");
        cmd.args(["switch", "--store-path", system])
            .current_dir(FLAKE_DIR);
        if trace {
            cmd.arg("--verbose");
        }
        cmd
    }

    fn record(&mut self, name: &'static str, outcome: Outcome, detail: Option<String>) {
        crate::ui::finish_step(name, outcome, detail.as_deref());
        let level = match outcome {
            Outcome::Ok => Level::Ok,
            Outcome::Skipped => Level::Info,
            Outcome::Failed => Level::Warn,
        };
        let msg = detail.as_ref().map_or_else(
            || format!("{name}: {}", fmt_outcome(outcome)),
            |d| format!("{name}: {}", d.clone()),
        );
        self.out.say(level, &msg);
        self.steps.push(StepReport {
            name,
            outcome,
            detail,
        });
    }

    /// Run a command, streaming its output straight through (or routing it
    /// through the persistent status bar / TUI when active).
    ///
    /// Passthrough is deliberate: `nixos-rebuild` is the step a human watches,
    /// and capturing it to re-emit later would turn a live progress display
    /// into a wall of text at the end. stdout of the child is inherited when
    /// not in live/TUI mode, which is safe here because this tool's own
    /// payload goes out in one write at the very end.
    fn run(&mut self, name: &'static str, cmd: &mut Command) -> bool {
        crate::ui::begin_step(self.out, name, None);
        let auth = auth_label_for(name, cmd);
        let auth_ref = auth.as_ref().map(|(s, d)| (*s, d.as_str()));
        match crate::ui::run_logged(cmd, auth_ref, self.notify, None) {
            Ok(s) if s.success() => {
                self.record(name, Outcome::Ok, None);
                true
            }
            Ok(s) => {
                self.record(name, Outcome::Failed, Some(s.to_string()));
                false
            }
            Err(e) => {
                self.record(name, Outcome::Failed, Some(e.to_string()));
                false
            }
        }
    }

    /// [`Runner::run`] with a time limit: past `limit` the child is killed
    /// and the step recorded as failed.
    fn run_timed(&mut self, name: &'static str, cmd: &mut Command, limit: Duration) -> bool {
        crate::ui::begin_step(self.out, name, None);
        if crate::ui::active() {
            let start = Instant::now();
            match crate::ui::run_logged(cmd, None, self.notify, Some(limit)) {
                Ok(s) if s.success() => {
                    self.record(name, Outcome::Ok, None);
                    return true;
                }
                Ok(_) if start.elapsed() >= limit => {
                    self.record(
                        name,
                        Outcome::Failed,
                        Some(format!("timed out after {} s; killed", limit.as_secs())),
                    );
                    return false;
                }
                Ok(s) => {
                    self.record(name, Outcome::Failed, Some(s.to_string()));
                    return false;
                }
                Err(e) => {
                    self.record(name, Outcome::Failed, Some(e.to_string()));
                    return false;
                }
            }
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.record(name, Outcome::Failed, Some(e.to_string()));
                return false;
            }
        };
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(s)) if s.success() => {
                    self.record(name, Outcome::Ok, None);
                    return true;
                }
                Ok(Some(s)) => {
                    self.record(name, Outcome::Failed, Some(s.to_string()));
                    return false;
                }
                Ok(None) if start.elapsed() >= limit => {
                    let _ = child.kill();
                    let _ = child.wait();
                    self.record(
                        name,
                        Outcome::Failed,
                        Some(format!("timed out after {} s; killed", limit.as_secs())),
                    );
                    return false;
                }
                Ok(None) => std::thread::sleep(ai_tools::POLL),
                Err(e) => {
                    self.record(name, Outcome::Failed, Some(e.to_string()));
                    return false;
                }
            }
        }
    }
}

/// Identify commands that may block on a user's password or fingerprint scan
/// (privilege helpers and `gitway-add`) so `notify::AuthWatch` can alert the user if the
/// terminal is unattended.
fn auth_label_for(step: &'static str, cmd: &Command) -> Option<(&'static str, String)> {
    let prog = cmd.get_program().to_str()?;
    let base = prog.rsplit('/').next().unwrap_or(prog);
    match base {
        "sudo" => Some(("sudo", format!("sudo ({step})"))),
        "doas" => Some(("doas", format!("doas ({step})"))),
        "run0" => Some(("run0", format!("run0 ({step})"))),
        "gitway-add" => Some(("gitway-add", "gitway-add (SSH signing key)".to_owned())),
        _ => None,
    }
}

const fn fmt_outcome(o: Outcome) -> &'static str {
    match o {
        Outcome::Ok => "ok",
        Outcome::Skipped => "skipped",
        Outcome::Failed => "failed",
    }
}

/// Execute the sequence. Returns the report and what became of the switch:
/// [`Switch::Done`] (switched), [`Switch::Failed`] (the build or the switch
/// failed), or [`Switch::NotAuthorized`] (the build finished but the switch's
/// password prompt went unanswered; `preflight --resume` finishes it). A failed
/// probe is worth reporting but is not a failed rebuild. `Err` means
/// authorization failed, the checkout could not be updated, or a `--resume` had
/// nothing to finish; nothing was built: building a tree other than the one
/// asked for is the failure the sync step exists to prevent, so it stops the
/// run rather than warning.
pub fn run(out: Out, opts: Options) -> Result<(RunReport, Switch), git_sync::Refusal> {
    // A resumed run reads the stopped run's state before any password prompt,
    // so a missing or stale file is reported without authentication.
    let (resume_bumps, opts) = resume_prologue(opts)?;
    let privilege = if opts.dry {
        None
    } else {
        Some(crate::auth::resolve()?)
    };
    let mut r = Runner {
        out,
        privilege,
        notify: opts.notify
            && (out.attended || std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()),
        steps: Vec::new(),
        flatpak: None,
        bumps: resume_bumps
            .as_ref()
            .map(|(b, _)| b.clone())
            .unwrap_or_default(),
        resume_system: resume_bumps.map(|(_, sys)| sys),
        built_system: None,
        gc_deferred: false,
    };

    // Authenticate before the TUI takes over the terminal, and before git,
    // network requests, lock updates, or cleanup can make the user wait.
    // The helper owns its cache; do not keep it alive beyond system policy.
    r.authenticate()?;
    let _ui_session = crate::ui::start(out, opts);
    // Until the switch and its postflight are over; a dry run switches
    // nothing. Released before the Flatpak update is followed, which can take
    // hours and survives a suspend (it runs in its own session).
    let sleep_lock = (!opts.dry).then(|| crate::sleep_lock::SleepLock::hold(out));
    wait_before_updates(&mut r, opts)?;
    sync_checkout(&mut r, opts)?;

    // Asking for the bump is the check the nag exists to prompt, so the nag
    // would only be noise on top of it.
    if !opts.update_vendored {
        vendored_nag(&mut r);
    }

    // --- update ---------------------------------------------------------
    if opts.no_update {
        let why = if opts.resume {
            "--resume"
        } else {
            "--no-update"
        };
        r.record("flake-update", Outcome::Skipped, Some(why.into()));
    } else {
        let mut cmd = Command::new("nix");
        cmd.args(["flake", "update"]).current_dir(FLAKE_DIR);
        github_token(&mut r, &mut cmd);
        // No input arguments at all is what makes `nix flake update` bump
        // every input, which is the full run.
        if opts.skills_only {
            cmd.arg(SKILLS_INPUT);
        }
        // A lock that was already modified is somebody's change (or an
        // earlier run's uncommitted bump), not this run's.
        let lock_was_dirty = deps_commit::changed(FLAKE_DIR, git_sync::LOCK);
        if r.run("flake-update", &mut cmd) {
            r.bumps.lock = !lock_was_dirty && deps_commit::changed(FLAKE_DIR, git_sync::LOCK);
        }
    }

    // --- garbage collection ---------------------------------------------
    // After a successful switch, as a rule (postflight): run here, it deleted
    // the downloads the build was about to need (2026-12-11, a crate bundle
    // fetched that morning). Here only when /nix is too full to build in.
    if opts.no_gc || opts.dry || opts.skills_only {
        r.record("garbage-collect", Outcome::Skipped, None);
    } else if disk::measure().is_low() {
        r.out.say(
            Level::Info,
            "/nix is low: collecting garbage before the build",
        );
        collect_garbage(&mut r, opts);
    } else {
        r.gc_deferred = true;
    }

    // --- vendored pins -------------------------------------------------
    // Garbage collection normally runs after the switch now; when /nix is low
    // it runs above, before this, and not after: the script builds each bump with
    // `nix build --no-link`, so nothing roots those outputs (or the fetched
    // .deb/tarball sources), and a GC that ran afterwards would delete them
    // only for the switch to download them again.
    if opts.update_vendored {
        update_vendored(&mut r, opts.dry);
    }

    // --- preflight disk --------------------------------------------------
    let before = progress::spin(out, "measuring disk", measure_disk);
    if out.format == crate::output::Format::Human {
        out.block(&disk::render(&before, "preflight"));
    }

    // Reclaim on request, or unasked when the disk is low enough that the
    // switch would probably die part-way. The second case is the whole reason
    // the threshold exists: a rebuild that fails at 99% full leaves a
    // half-written generation and no obvious cause.
    let reclaimed = maybe_reclaim(&mut r, &before, opts);

    // --- the switch ------------------------------------------------------
    let switch = switch_system(&mut r, opts);

    postflight(&mut r, opts, switch);

    let after = if opts.dry {
        None
    } else {
        let a = progress::spin(out, "measuring disk", measure_disk);
        if out.format == crate::output::Format::Human {
            out.block(&disk::render(&a, "postflight"));
        }
        Some(a)
    };
    drop(sleep_lock);

    // Last, after the closing disk report, so that the one wait that can
    // run for hours holds nothing else up and Ctrl-C at it loses no report.
    flatpak_finish(&mut r, opts);

    Ok((
        RunReport {
            host: HOST,
            dry_run: opts.dry,
            steps: r.steps,
            disk_before: before,
            disk_after: after,
            reclaimed,
        },
        switch,
    ))
}

/// The `--resume` prologue: load the stopped run's state (before any password
/// prompt), restore its bumps keeping only the paths still modified, and
/// return the effective options — behave as `--no-sync --no-update`, skipping
/// the out-of-band updates. A non-resume run passes through unchanged.
fn resume_prologue(
    opts: Options,
) -> Result<(Option<(deps_commit::Bumps, String)>, Options), git_sync::Refusal> {
    if !opts.resume {
        return Ok((None, opts));
    }
    let state = load_resume()?;
    let bumps = restored_bumps(state.bumps, |p| deps_commit::changed(FLAKE_DIR, p));
    let opts = Options {
        sync: false,
        no_update: true,
        update_vendored: false,
        update_ai_tools: false,
        check_appimages: false,
        update_appimages: false,
        update_flatpaks: (opts.update_flatpaks || state.update_flatpaks) && !opts.no_flatpak,
        detach_flatpak: opts.detach_flatpak || state.detach_flatpak,
        ..opts
    };
    Ok((Some((bumps, state.system)), opts))
}

/// Can a build use `/mnt/nix-tmp`? `Some(health)` to go ahead, `None` to
/// skip the switch. A broken scratch is repaired only on `--repair-scratch`:
/// restarting the unit unmounts the dead image and mounts the drive's current
/// one, or leaves the system-disk fallback when the drive is gone.
fn build_scratch(r: &mut Runner, opts: Options) -> Option<scratch::Health> {
    crate::ui::begin_step(r.out, "build-scratch", None);
    let health = scratch::check();
    let scratch::Health::Broken(why) = &health else {
        r.record("build-scratch", Outcome::Ok, Some(health.describe()));
        return Some(health);
    };
    if !opts.repair_scratch || opts.dry {
        r.record(
            "build-scratch",
            Outcome::Failed,
            Some(format!(
                "{why}; fix: sudo systemctl restart {} (or preflight --repair-scratch)",
                scratch::UNIT
            )),
        );
        return None;
    }
    // The restart fails, harmlessly, when the drive is gone: the stop half
    // has already unmounted the dead image. The re-check decides.
    // Absolute: doas keeps the caller's PATH.
    let mut restart = r.privileged("/run/current-system/sw/bin/systemctl");
    restart.args(["restart", scratch::UNIT]);
    // With the prompt handling every privileged step gets: the sudo
    // timestamp may have expired during the steps before this one.
    let auth = auth_label_for("build-scratch", &restart);
    let auth_ref = auth.as_ref().map(|(s, d)| (*s, d.as_str()));
    let _ = crate::ui::run_logged(&mut restart, auth_ref, r.notify, None);
    let after = scratch::check();
    if let scratch::Health::Broken(still) = &after {
        r.record(
            "build-scratch",
            Outcome::Failed,
            Some(format!(
                "{still} (a restart of {} did not fix it)",
                scratch::UNIT
            )),
        );
        return None;
    }
    r.record(
        "build-scratch",
        Outcome::Ok,
        Some(format!("repaired: {}", after.describe())),
    );
    Some(after)
}

/// Build (unprivileged), authorize, and switch — or, under `--dry`, run the
/// single dry-build that never writes a generation. Returns what became of the
/// switch so the caller reports the right exit code.
fn switch_system(r: &mut Runner, opts: Options) -> Switch {
    let Some(before) = build_scratch(r, opts) else {
        r.record(
            "nixos-rebuild",
            Outcome::Skipped,
            Some("build scratch unusable".into()),
        );
        return Switch::Failed;
    };

    if opts.dry {
        // The dry path keeps today's single `nixos-rebuild dry-build`: nothing
        // is written, so there is nothing to authorize or root against a GC.
        let cmd = r.rebuild_command(true, opts.trace);
        return if rebuild(r, cmd, &before) {
            Switch::Done
        } else {
            Switch::Failed
        };
    }

    // Build the system closure as the user, rooted at the out-link so a GC (a
    // resumed run collects before switching) cannot delete it.
    let system = match nixos_build(r, opts, &before) {
        Built::System(system) => system,
        Built::Failed => {
            r.record(
                "nixos-rebuild",
                Outcome::Skipped,
                Some("the build failed".into()),
            );
            return Switch::Failed;
        }
        Built::DownloadsFailed => {
            r.record(
                "nixos-rebuild",
                Outcome::Skipped,
                Some("the build's downloads failed".into()),
            );
            return Switch::DownloadsFailed;
        }
    };
    r.built_system = Some(system.clone());

    // A resumed run rebuilt from the tree as it is now; say so when that is
    // not the system the stopped run built, before the password is asked.
    if let Some(old) = r.resume_system.as_deref() {
        if old != system {
            r.out.say(
                Level::Warn,
                &format!(
                    "the checkout now builds {system}, not {old} as the stopped run did; switching the new build"
                ),
            );
        }
    }
    // Authorize the switch right before it runs, so the password prompt, if
    // any, comes with the build already finished — not after an hour of
    // updates while the sudo cache silently expired.
    if let Some(helper) = r.privilege {
        r.out
            .say(Level::Info, "the build is done; authorize the switch");
        let mut cmd = helper.authenticate(std::io::stdin().is_terminal());
        if !r.run("authorize", &mut cmd) {
            write_resume(&r.bumps, &system, opts);
            r.record(
                "nixos-rebuild",
                Outcome::Skipped,
                Some(format!(
                    "not authorized: no answer to the {} prompt; resume with: preflight --resume",
                    helper.name()
                )),
            );
            return Switch::NotAuthorized;
        }
    }

    let cmd = r.switch_command(&system, opts.trace);
    if rebuild(r, cmd, &before) {
        // The switch landed: a stopped run's state is no longer needed (the
        // out-link, a GC root, still keeps the built closure for rollback).
        let _ = std::fs::remove_file(resume_file());
        Switch::Done
    } else {
        Switch::Failed
    }
}

/// What the system build came to.
enum Built {
    /// The system's store path.
    System(String),
    Failed,
    /// Only downloads failed, and still did after the retries.
    DownloadsFailed,
}

/// Build the system closure as the user (no privilege helper), under the same
/// scratch watchdog as the switch, and root it at the out-link so a GC cannot
/// collect it before the switch (or across a resume). The store path is read
/// back from the out-link rather than the child's stdout, which the UI may
/// pipe.
///
/// `--keep-going`: one failed derivation no longer stops the others, so a
/// failure leaves everything else built. When every derivation that failed is
/// a download (`sources::classify`), each one is fetched again on its own and
/// the build re-run, up to three times with growing pauses; a re-run builds
/// only what is still missing. A hash mismatch is not retried: the pin is
/// wrong, not the network.
fn nixos_build(r: &mut Runner, opts: Options, before: &scratch::Health) -> Built {
    const NAME: &str = "nixos-build";
    crate::ui::begin_step(r.out, NAME, None);
    let out_link = home().join(".local/state/preflight-system");
    if let Some(parent) = out_link.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let attr = format!(".#nixosConfigurations.{HOST}.config.system.build.toplevel");
    let mut retries = 0;
    loop {
        if opts.network_wait && !online_for_build(r) {
            return Built::DownloadsFailed;
        }
        let mut cmd = Command::new("nix");
        cmd.arg("build")
            .arg("--keep-going")
            .arg("--out-link")
            .arg(&out_link)
            .args(["--option", "warn-dirty", "false"])
            .args(["--option", "max-silent-time", MAX_SILENT_TIME])
            .arg(&attr)
            .current_dir(FLAKE_DIR)
            // stdout carries the one JSON envelope; the store path is read
            // back from the out-link instead.
            .stdout(std::io::stderr());
        if opts.trace {
            cmd.args(["--show-trace", "--verbose"]);
        }
        let watch = || scratch::lost(before, &scratch::check());
        let guard = crate::ui::Guard {
            limit: None,
            watch: Some(&watch),
        };
        let status = match crate::ui::run_guarded(&mut cmd, None, r.notify, guard) {
            Ok((_, Some(why))) => {
                r.record(NAME, Outcome::Failed, Some(format!("stopped: {why}")));
                return Built::Failed;
            }
            Ok((s, None)) => s,
            Err(e) => {
                r.record(NAME, Outcome::Failed, Some(e.to_string()));
                return Built::Failed;
            }
        };
        if status.success() {
            return built_system(r, &out_link, retries);
        }
        let sources::Failure::Downloads(failed) = sources::classify(FLAKE_DIR, &attr) else {
            r.record(NAME, Outcome::Failed, Some(status.to_string()));
            return Built::Failed;
        };
        let names = failed
            .iter()
            .map(|d| sources::short_name(d))
            .collect::<Vec<_>>()
            .join(", ");
        let Some(&pause) = DOWNLOAD_RETRY_PAUSES.get(retries) else {
            r.record(
                NAME,
                Outcome::Failed,
                Some(format!(
                    "downloads failed after {} retries: {names}",
                    DOWNLOAD_RETRY_PAUSES.len()
                )),
            );
            return Built::DownloadsFailed;
        };
        retries += 1;
        r.out.say(
            Level::Warn,
            &format!(
                "downloads failed: {names}; retrying in {pause} s ({retries}/{})",
                DOWNLOAD_RETRY_PAUSES.len()
            ),
        );
        std::thread::sleep(Duration::from_secs(pause));
        if opts.network_wait && !online_for_build(r) {
            return Built::DownloadsFailed;
        }
        for drv in &failed {
            if let Err(why) = sources::refetch(drv, MAX_SILENT_TIME) {
                r.record(NAME, Outcome::Failed, Some(why));
                return Built::Failed;
            }
        }
    }
}

/// Pause before the git sync, the flake update and the vendored check, which
/// all fail without a network. A run that does none of them (`--no-sync
/// --no-update`), and a dry run, wait only where they build.
fn wait_before_updates(r: &mut Runner, opts: Options) -> Result<(), git_sync::Refusal> {
    let needed = opts.sync || !opts.no_update || opts.update_vendored;
    if !opts.network_wait || opts.dry || !needed || wait_for_network(r, "the update checks") {
        return Ok(());
    }
    Err(git_sync::Refusal {
        code: "NETWORK_UNREACHABLE",
        exit: crate::output::Exit::Failure,
        message: format!("no network for {} min", net::LIMIT.as_secs() / 60),
        hint: "preflight --no-sync --no-update   # build the checkout as it is".into(),
    })
}

/// Pause while the binary cache is unreachable (see [`net`]). `false` when it
/// stayed so for [`net::LIMIT`].
fn wait_for_network(r: &mut Runner, before: &str) -> bool {
    if net::online() {
        return true;
    }
    let minutes = net::LIMIT.as_secs() / 60;
    r.out.say(
        Level::Warn,
        &format!(
            "no network: {} is unreachable; paused before {before}, resuming when it answers (gives up after {minutes} min; Ctrl-C stops; --no-network-wait builds anyway)",
            net::HOST
        ),
    );
    if net::wait_until(net::online, net::LIMIT) {
        r.out.say(Level::Info, "the network is back; resuming");
        return true;
    }
    false
}

/// [`wait_for_network`] ahead of a system build, recording the build as failed
/// when the network never came back.
fn online_for_build(r: &mut Runner) -> bool {
    let online = wait_for_network(r, "the build");
    if !online {
        let minutes = net::LIMIT.as_secs() / 60;
        r.record(
            "nixos-build",
            Outcome::Failed,
            Some(format!("no network for {minutes} min")),
        );
    }
    online
}

/// The finished build, read back from the out-link and checked.
fn built_system(r: &mut Runner, out_link: &Path, retries: usize) -> Built {
    const NAME: &str = "nixos-build";
    match std::fs::read_link(out_link) {
        Ok(path) if is_system_closure(&path) => {
            let path = path.display().to_string();
            let detail = match retries {
                0 => path.clone(),
                1 => format!("{path} (after 1 retry: downloads)"),
                n => format!("{path} (after {n} retries: downloads)"),
            };
            r.record(NAME, Outcome::Ok, Some(detail));
            Built::System(path)
        }
        Ok(path) => {
            r.record(
                NAME,
                Outcome::Failed,
                Some(format!(
                    "{} is not a NixOS system in the store",
                    path.display()
                )),
            );
            Built::Failed
        }
        Err(e) => {
            r.record(
                NAME,
                Outcome::Failed,
                Some(format!("out-link unreadable: {e}")),
            );
            Built::Failed
        }
    }
}

/// A store path that is a NixOS system: what `--store-path` switches to.
fn is_system_closure(path: &Path) -> bool {
    path.starts_with("/nix/store")
        && path.components().count() == 4
        && path.join("bin/switch-to-configuration").is_file()
}

/// The switch, watched: when the scratch it started on stops being usable,
/// the build is stopped at once instead of hanging on a vanished drive.
fn rebuild(r: &mut Runner, mut cmd: Command, before: &scratch::Health) -> bool {
    const NAME: &str = "nixos-rebuild";
    crate::ui::begin_step(r.out, NAME, None);
    let auth = auth_label_for(NAME, &cmd);
    let auth_ref = auth.as_ref().map(|(s, d)| (*s, d.as_str()));
    let watch = || scratch::lost(before, &scratch::check());
    let guard = crate::ui::Guard {
        limit: None,
        watch: Some(&watch),
    };
    match crate::ui::run_guarded(&mut cmd, auth_ref, r.notify, guard) {
        Ok((_, Some(why))) => {
            r.record(NAME, Outcome::Failed, Some(format!("stopped: {why}")));
            false
        }
        Ok((s, None)) if s.success() => {
            r.record(NAME, Outcome::Ok, None);
            true
        }
        Ok((s, None)) => {
            r.record(NAME, Outcome::Failed, Some(s.to_string()));
            false
        }
        Err(e) => {
            r.record(NAME, Outcome::Failed, Some(e.to_string()));
            false
        }
    }
}

/// Free space plus what is reclaimable. `vacuum` walks the caches for the
/// second number, which is the slow part and the reason for the spinner.
fn measure_disk() -> disk::Report {
    let mut d = disk::measure();
    d.reclaimable_bytes = disk::reclaimable();
    d
}

/// Load the signing key, then bring the checkout up to date with origin.
///
/// First, before any step that reads the tree: the vendored bump, the flake
/// update and the switch must all see origin's code. The key goes into the
/// agent before the fetch because both the fetch and the flake update can
/// need it.
fn sync_checkout(r: &mut Runner, opts: Options) -> Result<(), git_sync::Refusal> {
    if opts.sync || !opts.no_update {
        let key = home().join(".ssh/id_ed25519");
        r.run(
            "gitway-add",
            Command::new("gitway-add").arg(&key).current_dir(FLAKE_DIR),
        );
    }
    if !opts.sync {
        let why = if opts.resume { "--resume" } else { "--no-sync" };
        r.record("git-sync", Outcome::Skipped, Some(why.into()));
        return Ok(());
    }
    crate::ui::begin_step(r.out, "git-sync", opts.branch);
    let req = git_sync::Request {
        dir: FLAKE_DIR,
        branch: opts.branch,
        dry: opts.dry,
    };
    match git_sync::sync(req) {
        Ok(synced) => {
            // The build is origin's code plus these, so say so. Usually they
            // are this tool's own leftovers (vendored pins awaiting a deps
            // commit); occasionally an experiment someone forgot.
            if !synced.carried.is_empty() {
                r.out.say(
                    Level::Warn,
                    &format!(
                        "building with uncommitted changes: {}",
                        synced.carried.join(", ")
                    ),
                );
            }
            r.record("git-sync", Outcome::Ok, Some(synced.line));
        }
        // --dry promises no changes and builds nothing real, so a refusal
        // there is reported, not fatal.
        Err(e) if opts.dry => r.record(
            "git-sync",
            Outcome::Failed,
            Some(format!("would refuse: {}", e.message)),
        ),
        Err(e) => return Err(e),
    }
    Ok(())
}

/// `nix-collect-garbage` and the journal vacuum.
///
/// `--delete-older-than 7d` keeps a week of generations, so a bad switch can
/// still be rolled back. `--gc-all` swaps in `-d`, which deletes every old
/// generation: much more space, no rollback. The default is the cautious one
/// because losing rollback is not visible until the day you need it.
fn collect_garbage(r: &mut Runner, opts: Options) {
    let mut gc = r.privileged("nix-collect-garbage");
    gc.arg("--verbose");
    if opts.gc_all {
        gc.arg("-d");
    } else {
        gc.args(["--delete-older-than", "7d"]);
    }
    r.run("garbage-collect", &mut gc);
    r.run(
        "journal-vacuum",
        r.privileged("journalctl")
            .arg(format!("--vacuum-time={}d", opts.journal_days)),
    );
}

/// Keep the system's downloaded sources (crate bundles, `.deb`s, tarballs:
/// the fixed-output inputs of its build) as GC roots, replacing the previous
/// set, so the next build never fetches an unchanged one again. Never fails
/// the run.
fn keep_sources(r: &mut Runner) {
    const NAME: &str = "keep-sources";
    let Some(system) = r.built_system.clone() else {
        r.record(NAME, Outcome::Skipped, Some("no system was built".into()));
        return;
    };
    crate::ui::begin_step(r.out, NAME, None);
    let kept = sources::downloads_of(&system)
        .and_then(|paths| sources::keep(&sources_dir(), &paths).map(|n| (n, paths)));
    match kept {
        Ok((n, paths)) => {
            let size = disk::human(sources::size_of(&paths));
            r.record(
                NAME,
                Outcome::Ok,
                Some(format!("{n} downloads kept ({size})")),
            );
        }
        Err(e) => r.record(NAME, Outcome::Failed, Some(e)),
    }
}

/// Everything after the switch except the closing disk report.
fn postflight(r: &mut Runner, opts: Options, switch: Switch) {
    // Before the garbage collection, so the sources just rooted survive it.
    if switch == Switch::Done && !opts.dry && !opts.skills_only {
        keep_sources(r);
    }
    if r.gc_deferred {
        if switch == Switch::Done {
            collect_garbage(r, opts);
        } else {
            r.record(
                "garbage-collect",
                Outcome::Skipped,
                Some(
                    "deferred; the switch did not complete, so downloads are kept for the next run"
                        .into(),
                ),
            );
        }
    }
    if switch == Switch::Done && !opts.dry && !opts.skills_only {
        mirror_etc(r);
        mcpctl(r, opts.mcp_deploy);
    }

    // After the mirror, which has to copy the tree that was built: the
    // commit switches the checkout back to a tree without the bumps.
    commit_bumps(r, opts, switch);

    // Not gated on the switch: AppImages live outside the system closure, so
    // an explicitly requested update may still be useful after a failed
    // switch.  Routine rebuilds do not contact Gear Lever at all.
    if opts.check_appimages && !opts.skills_only {
        appimages(r, opts);
    }

    if opts.update_flatpaks && switch == Switch::Done && !opts.dry && !opts.skills_only {
        flatpak_start(r);
    } else if opts.no_flatpak {
        r.record(
            "flatpak-update",
            Outcome::Skipped,
            Some("--no-flatpak".into()),
        );
    }

    // Not gated on the switch: these tools live outside the system closure,
    // so a failed switch is no reason to leave them stale.
    if opts.update_ai_tools {
        update_ai_tools(r, opts.dry);
    }
}

/// Commit what the run bumped on a `chore/deps-bump-<date>` branch.
///
/// `deps_commit` has the policy; this decides whether it applies. Every way
/// out names the paths, so a bump left uncommitted is never silent.
fn commit_bumps(r: &mut Runner, opts: Options, switch: Switch) {
    if r.bumps.is_empty() {
        r.record(
            "deps-commit",
            Outcome::Skipped,
            Some("nothing bumped".into()),
        );
        return;
    }
    let paths = r.bumps.paths();
    let why = if opts.no_commit {
        Err("--no-commit".to_owned())
    } else if opts.dry {
        Err("dry run".to_owned())
    } else if switch == Switch::Done {
        deps_commit::base(FLAKE_DIR)
    } else if switch == Switch::DownloadsFailed {
        Err("the build's downloads failed".to_owned())
    } else if switch == Switch::NotAuthorized {
        Err("the switch was not authorized; preflight --resume finishes it".to_owned())
    } else {
        Err("the switch failed".to_owned())
    };
    let base = match why {
        Ok(b) => b,
        Err(why) => {
            let detail = format!("{why}; left uncommitted: {}", paths.join(", "));
            // Skipped steps print only under --verbose; a skip nobody asked
            // for must still be seen.
            if !(opts.no_commit || opts.dry) {
                r.out.say(Level::Warn, &format!("deps-commit: {detail}"));
            }
            r.record("deps-commit", Outcome::Skipped, Some(detail));
            return;
        }
    };

    // CI's Skills Drift check fails a lock that moves `construct` without
    // the copy of its skills that `.github/skills/` carries.
    if r.bumps.lock && deps_commit::construct_moved(FLAKE_DIR) {
        // `nix run` from the checkout, so the tool and the skill list it
        // carries match the tree it rewrites.
        let mut cmd = Command::new("nix");
        cmd.args(["run", "--option", "warn-dirty", "false", ".#sync-skills"])
            .current_dir(FLAKE_DIR)
            .stdout(std::io::stderr());
        // Inherited by the `nix flake prefetch` the tool runs.
        if let Some(token) = gh_token() {
            cmd.env("NIX_CONFIG", nix_config_with_token(&token));
        }
        // Without the re-synced skills the lock bump would fail CI's Skills
        // Drift check, so a failure leaves everything uncommitted.
        if r.run("sync-skills", &mut cmd) {
            r.bumps.skills = deps_commit::changed(FLAKE_DIR, deps_commit::SKILLS_DIR);
        } else {
            let detail = format!("sync-skills failed; left uncommitted: {}", paths.join(", "));
            r.out.say(Level::Warn, &format!("deps-commit: {detail}"));
            r.record("deps-commit", Outcome::Skipped, Some(detail));
            return;
        }
    }

    // The switch can restart `gitway-agent.service`, which empties the agent,
    // so the signed commit would fail. Reload the signing key when `ssh-add
    // -l` reports none (or no agent); if that fails, let the commit attempt
    // proceed — its error already says to load the key.
    if !Command::new("ssh-add")
        .arg("-l")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
    {
        r.run(
            "gitway-add",
            Command::new("gitway-add")
                .arg(home().join(".ssh/id_ed25519"))
                .current_dir(FLAKE_DIR),
        );
    }

    let date = jiff::Timestamp::now().strftime("%Y-%m-%d").to_string();
    crate::ui::begin_step(r.out, "deps-commit", None);
    match deps_commit::commit(FLAKE_DIR, &base, &r.bumps, &date) {
        Ok(c) => r.record(
            "deps-commit",
            Outcome::Ok,
            Some(format!(
                "{} on {} ({}); {base} is back without them. Not pushed: git -C {FLAKE_DIR} push -u origin {}",
                c.commit,
                c.branch,
                r.bumps.paths().join(", "),
                c.branch
            )),
        ),
        Err(e) => r.record("deps-commit", Outcome::Failed, Some(e)),
    }
}

/// Reclaim on request, or unasked when the disk is low enough that the switch
/// would probably die part-way. The second case is the whole reason the
/// threshold exists: a rebuild that fails at 99% full leaves a half-written
/// generation and no obvious cause.
fn maybe_reclaim(r: &mut Runner, before: &disk::Report, opts: Options) -> Option<disk::Reclaimed> {
    if opts.dry || !(opts.reclaim || before.is_low()) {
        return None;
    }
    if before.is_low() && !opts.reclaim {
        r.out.say(
            Level::Warn,
            &format!(
                "only {} free on /nix — reclaiming safe caches before the switch",
                disk::human(before.primary_available())
            ),
        );
    }
    crate::ui::begin_step(r.out, "disk-reclaim", None);
    match disk::reclaim() {
        Ok(got) => {
            r.record(
                "disk-reclaim",
                Outcome::Ok,
                Some(format!("freed {}", disk::human(got.freed_bytes))),
            );
            Some(got)
        }
        Err(e) => {
            r.record("disk-reclaim", Outcome::Failed, Some(e.to_string()));
            None
        }
    }
}

fn home() -> std::path::PathBuf {
    std::env::var_os("HOME").map_or_else(|| std::path::PathBuf::from("/root"), Into::into)
}

/// Nag if the version+hash pins have not been checked in a month.
fn vendored_nag(r: &mut Runner) {
    let stamp = home().join(".cache/bravais-vendored-check");
    let stale = std::fs::metadata(&stamp)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_none_or(|age| age.as_secs() > VENDORED_NAG_DAYS * 86_400);
    if stale {
        r.out.say(
            Level::Warn,
            "vendored binaries unchecked for 30+ days — run: nix run .#update-vendored -- --check   (or: preflight --update-vendored)",
        );
        if let Some(parent) = stamp.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&stamp, b"");
    }
}

/// Files `update-vendored` rewrites. `browseros` is the one pin that
/// lives outside `pkgs/`, inline in the browsers bundle.
const VENDORED_PATHS: &[&str] = &["pkgs", "modules/packages/browsers.nix"];

/// Bump the vendored upstream binaries by running `update-vendored`
/// (pkgs/update-vendored) from the checkout, `nix run .#update-vendored`, so
/// the updater and the pin files it edits always come from the same tree.
///
/// The tool stays the single implementation of the bump logic; this only
/// drives it. Two consequences shape the step:
///
/// - Its stdout is sent to OUR stderr. It prints a progress line per package
///   and a summary table, and with `--json` this process's stdout must carry
///   exactly one payload.
/// - It exits 0 even when a package fails (the monthly nag relies on that),
///   so its status cannot say what happened. Instead the step reports which
///   pinned files `git` sees as changed afterwards, against the set changed
///   before it ran; per-package failures are in the tool's summary block.
///
/// It gets `gh auth token` as `GITHUB_TOKEN` (and as a `NIX_CONFIG` access
/// token): a full run makes some twenty GitHub API calls, a third of the
/// anonymous hourly limit.
///
/// A failure here is recorded but does not stop the switch. A bump whose
/// build fails is reverted by the tool itself (its default; `--keep-failed`
/// keeps it), so it no longer reaches the switch to fail it hours later.
fn update_vendored(r: &mut Runner, dry: bool) {
    let before = changed_vendored_files();
    let mut cmd = Command::new("nix");
    cmd.args([
        "run",
        "--option",
        "warn-dirty",
        "false",
        ".#update-vendored",
        "--",
    ])
    .current_dir(FLAKE_DIR)
    .stdout(std::io::stderr());
    // Without it the tool exits 0 even when every lookup failed.
    cmd.arg("--strict");
    // --dry promises no changes, and --check is exactly the tool's
    // report-only mode.
    if dry {
        cmd.arg("--check");
    }
    // The tool authenticates its own API calls with GITHUB_TOKEN and hands
    // it on to the nix it runs; NIX_CONFIG covers this outer `nix run`.
    if let Some(token) = gh_token() {
        cmd.env("NIX_CONFIG", nix_config_with_token(&token));
        cmd.env("GITHUB_TOKEN", token);
    }
    // A failed run may still have bumped the packages it could reach, so the
    // pins are compared either way.
    let complete = r.run("update-vendored", &mut cmd);

    // The monthly nag measures time since the last complete check.
    if complete {
        let stamp = home().join(".cache/bravais-vendored-check");
        if let Some(parent) = stamp.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&stamp, b"");
    }

    if dry {
        return;
    }
    // Diff against the pre-run set, so files the working tree had already
    // modified are not reported as bumps.
    let bumped: Vec<String> = changed_vendored_files()
        .into_iter()
        .filter(|f| !before.contains(f))
        .collect();
    let detail = if bumped.is_empty() {
        "no pins changed".to_owned()
    } else {
        format!("changed: {}", bumped.join(", "))
    };
    if complete {
        r.record("vendored-pins", Outcome::Ok, Some(detail));
    } else {
        r.record(
            "vendored-pins",
            Outcome::Failed,
            Some(format!("not every package was checked or built; {detail}")),
        );
    }
    r.bumps.vendored = bumped;
}

/// Paths under [`VENDORED_PATHS`] that differ from `HEAD`. Empty if `git` is
/// unavailable, which only costs the report its detail.
fn changed_vendored_files() -> Vec<String> {
    Command::new("git")
        .args(["diff", "--name-only", "HEAD", "--"])
        .args(VENDORED_PATHS)
        .current_dir(FLAKE_DIR)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Run every installed AI tool's own updater, one at a time.
///
/// Serial on purpose: each is a download that prints its own progress, and
/// interleaving a dozen of those on one terminal would make every one of them
/// unreadable to save a minute or two. The updater's stdout goes to OUR stderr,
/// as in `update_vendored`, so `--json` keeps one payload on stdout; its stdin
/// is null so that no prompt can hang the run (see `ai_tools::TOOLS`). A
/// failure is recorded and the next tool still runs.
fn update_ai_tools(r: &mut Runner, dry: bool) {
    let path = std::env::var_os("PATH").unwrap_or_default();
    for tool in ai_tools::TOOLS {
        let Some(bin) = ai_tools::resolve(tool.program, &path) else {
            r.record(tool.step, Outcome::Skipped, Some("not installed".into()));
            continue;
        };
        if tool.kind == ai_tools::Kind::SelfUpdater && ai_tools::in_nix_store(&bin) {
            r.record(
                tool.step,
                Outcome::Skipped,
                Some(format!(
                    "{} is Nix-managed; it updates with the flake",
                    tool.program
                )),
            );
            continue;
        }
        if dry {
            r.record(
                tool.step,
                Outcome::Skipped,
                Some(format!("dry run; would run: {}", tool.command_line())),
            );
            continue;
        }
        r.out
            .say(Level::Info, &format!("running: {}", tool.command_line()));
        let mut cmd = Command::new(&bin);
        cmd.args(tool.args)
            .stdin(Stdio::null())
            .stdout(std::io::stderr());
        r.run_timed(tool.step, &mut cmd, ai_tools::TIMEOUT);
    }
}

/// Report which AppImages have updates, and apply them on request.
///
/// Gear Lever does the checking (see `appimages` for why); this step only
/// asks it, reports, and -- under `--update-appimages` -- runs its updater,
/// and only when there is something to update, since Gear Lever's own
/// `--update --all` re-checks every source before it says so.
///
/// Never fatal: a missing Gear Lever or a dead link is a reported step, not a
/// failed rebuild.
fn appimages(r: &mut Runner, opts: Options) {
    if !opts.check_appimages {
        r.record(
            "appimage-check",
            Outcome::Skipped,
            Some("AppImage updates not requested".into()),
        );
        return;
    }
    if !appimages::gear_lever_installed() {
        r.record(
            "appimage-check",
            Outcome::Skipped,
            Some(format!(
                "Gear Lever ({}) not installed; nothing checks AppImages",
                appimages::GEAR_LEVER
            )),
        );
        return;
    }
    crate::ui::begin_step(r.out, "appimage-check", Some("checking AppImages"));
    let report = match progress::spin(r.out, "checking AppImages for updates", appimages::check) {
        Ok(rep) => rep,
        Err(e) => {
            r.record("appimage-check", Outcome::Failed, Some(e));
            return;
        }
    };

    // Outside Gear Lever, nothing checks a file. One that embeds update
    // information would be checked once integrated, so it gets the hint; one
    // without updates itself or not at all, which is worth knowing but not a
    // warning on every run.
    for u in &report.unmanaged {
        match &u.update_info {
            Some(info) => r.out.say(
                Level::Warn,
                &format!(
                    "{} is not managed by Gear Lever, so its updates ({info}) go unchecked — run: flatpak run {} --integrate '{}'",
                    appimages::file_name(&u.path),
                    appimages::GEAR_LEVER,
                    u.path
                ),
            ),
            None => r.out.say(
                Level::Info,
                &format!(
                    "{} carries no update information; it updates itself or by hand",
                    appimages::file_name(&u.path)
                ),
            ),
        }
    }

    let names: Vec<&str> = report.updates.iter().map(|u| u.name.as_str()).collect();
    let mut detail = format!("{} managed", report.managed);
    if report.updates.is_empty() {
        detail.push_str(", all current");
    } else {
        let _ = write!(detail, ", {} update(s): {}", names.len(), names.join(", "));
    }
    if !report.unmanaged.is_empty() {
        let _ = write!(detail, "; {} outside Gear Lever", report.unmanaged.len());
    }
    r.record("appimage-check", Outcome::Ok, Some(detail));

    if report.updates.is_empty() {
        return;
    }
    if !opts.update_appimages {
        r.out.say(
            Level::Warn,
            &format!(
                "{} AppImage update(s) available — run: preflight --update-appimages   (or: {})",
                names.len(),
                appimages::update_command()
            ),
        );
        return;
    }
    if opts.dry {
        r.record(
            "appimage-update",
            Outcome::Skipped,
            Some(format!(
                "dry run; would run: {}",
                appimages::update_command()
            )),
        );
        return;
    }
    for u in report.updates.iter().filter(|u| u.running == Some(true)) {
        r.out.say(
            Level::Warn,
            &format!(
                "{} is running; Gear Lever will skip it — close it and re-run to update",
                u.name
            ),
        );
    }
    r.out.say(
        Level::Info,
        &format!("running: {}", appimages::update_command()),
    );
    let mut cmd = appimages::gear_lever(appimages::UPDATE_ARGS);
    cmd.stdout(std::io::stderr());
    r.run_timed("appimage-update", &mut cmd, ai_tools::TIMEOUT);
}

/// Mirror the working tree into /etc/nixos.
///
/// A lean true mirror: `--delete` so removals propagate, excluding VCS
/// internals, the build symlink and agent-local context. Measured no-op cost on
/// this tree is ~0.05 s, so it is deliberately NOT gated on a diff -- the gate
/// would cost more to maintain than the copy it skips.
fn mirror_etc(r: &mut Runner) {
    r.run(
        "mirror-etc-nixos",
        r.privileged("rsync").args([
            "-a",
            "--delete",
            "--delete-excluded",
            "--exclude=.git/",
            "--exclude=result",
            "--exclude=.claude/",
            &format!("{FLAKE_DIR}/"),
            "/etc/nixos/",
        ]),
    );
}

/// Reconcile MCP host configs with the manifest.
///
/// Reports drift by default; deploys only with `--mcp-deploy`. That split is
/// deliberate and the reason is visible in mcpctl's own output: it REFUSES a
/// host whose process is currently running, reporting
///
///   `ClaudeCode` — `claude` is running and rewrites its own config; exit it first
///
/// and a rebuild is usually run from inside exactly such a session. An
/// automatic deploy would therefore skip ~/.claude.json -- the file most likely
/// to be stale -- while exiting 0 and looking like it worked. So the deploy is
/// opt-in, and whatever it could not write is raised as a warning rather than
/// buried in a success.
///
/// Note the manifest is the one in the `mcp-servers` flake input, which sees
/// PUSHED content only. A change that is merely committed is not what runs
/// here; landing one takes commit, push, then `nix flake update mcp-servers`.
fn mcpctl(r: &mut Runner, deploy: bool) {
    const REPO: &str = "/spacecraft-software/mcp-servers";
    if !Path::new(REPO).exists() {
        r.record("mcpctl", Outcome::Skipped, Some("no repo".into()));
        return;
    }

    let mut cmd = Command::new("mcpctl");
    cmd.args(["deploy", "--json", "--repo", REPO]);
    if deploy {
        cmd.arg("--yes");
    } else {
        cmd.arg("--dry-run");
    }
    let label = if deploy {
        "deploying MCP host configs"
    } else {
        "checking MCP host configs"
    };
    crate::ui::begin_step(r.out, "mcpctl", Some(label));
    let Ok(out) = progress::spin(r.out, label, || cmd.output()) else {
        r.record("mcpctl", Outcome::Skipped, Some("mcpctl absent".into()));
        return;
    };
    if !out.status.success() {
        r.record("mcpctl", Outcome::Failed, Some("mcpctl failed".into()));
        return;
    }
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        r.record("mcpctl", Outcome::Failed, Some("unparseable output".into()));
        return;
    };
    let data = v.get("data").unwrap_or(&v);

    let dirty = data
        .get("files")
        .and_then(|f| f.as_array())
        .map_or(0, |fs| {
            fs.iter()
                .filter(|f| f.get("dirty").and_then(serde_json::Value::as_bool) == Some(true))
                .count()
        });

    // Every entry here is a host mcpctl could not write. Raised individually
    // because each names the process the user has to exit, and a count alone
    // would not tell them which.
    let blocked: Vec<String> = data
        .get("blocked")
        .and_then(|b| b.as_array())
        .map(|bs| {
            bs.iter()
                .filter_map(|b| b.as_str().map(ToOwned::to_owned))
                .collect()
        })
        .unwrap_or_default();
    for b in &blocked {
        r.out
            .say(Level::Warn, &format!("mcpctl could not write: {b}"));
    }

    if deploy {
        r.record(
            "mcpctl-deploy",
            Outcome::Ok,
            Some(format!("{dirty} deployed, {} blocked", blocked.len())),
        );
    } else {
        if dirty > 0 {
            // The hint has to be runnable as printed (CLI Standard §5):
            // preflight runs from the bravais checkout, so a bare
            // `mcpctl deploy --yes` exits with "no mcp.toml in ... or any
            // parent". Hence --repo in the suggestion.
            r.out.say(
                Level::Warn,
                &format!(
                    "{dirty} MCP host config(s) drifted — run: mcpctl deploy --yes --repo {REPO}   (or: preflight --mcp-deploy)"
                ),
            );
        }
        r.record(
            "mcpctl-drift",
            Outcome::Ok,
            Some(format!("{dirty} drifted")),
        );
    }
}

/// Hand `cmd` the `gh` CLI's GitHub token as a Nix `access-tokens` entry.
///
/// Unauthenticated, Nix resolves every `github:` input through the GitHub
/// REST API at 60 requests an hour per IP, and a bare `nix flake update`
/// (every full run) spends that in one go: 2026-09-27 died with
/// `HTTP error 403 ... API rate limit exceeded` on `nixpkgs-unstable`.
/// Authenticated, the limit is 5000.
///
/// The token comes from `gh auth token` (the keyring) on every run and lives
/// only in this child's environment -- never in a file, the store, the step
/// report or the log. `extra-access-tokens` appends to any configured tokens
/// instead of replacing them, and an inherited `NIX_CONFIG` is kept. Never
/// fatal: without `gh`, or logged out, the update runs anonymously as before.
fn github_token(r: &mut Runner, cmd: &mut Command) {
    let Some(token) = gh_token() else {
        r.record(
            "github-token",
            Outcome::Skipped,
            Some("no `gh auth token`; anonymous GitHub API limit (60/h)".into()),
        );
        return;
    };
    cmd.env("NIX_CONFIG", nix_config_with_token(&token));
    r.record("github-token", Outcome::Ok, Some("from gh".into()));
}

/// `$NIX_CONFIG` with an `extra-access-tokens` line for github.com appended.
fn nix_config_with_token(token: &str) -> String {
    let line = format!("extra-access-tokens = github.com={token}");
    match std::env::var("NIX_CONFIG") {
        Ok(prior) if !prior.trim().is_empty() => format!("{prior}\n{line}"),
        _ => line,
    }
}

/// `gh auth token` for github.com, never stored: passed to one command at a
/// time (the anonymous GitHub API limit is 60 requests an hour).
fn gh_token() -> Option<String> {
    Command::new("gh")
        .args(["auth", "token", "--hostname", "github.com"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .filter(|t| !t.is_empty())
}

/// The log the detached Flatpak update writes. The same path as the Nushell
/// `flatpak-log` and `rebuild-classic.sh`'s `FLATPAK_LOG`, so every watcher reads one
/// file whichever implementation started the update.
pub fn flatpak_log() -> PathBuf {
    home().join(".local/state/flatpak-update.log")
}

/// The full output of the last TUI run, rewritten by each one. The TUI's
/// alternate screen takes the output with it and its buffer holds only the
/// newest lines, so this file is where a failure's whole trace survives.
pub fn run_log() -> PathBuf {
    home().join(".local/state/preflight-last-run.log")
}

/// The stopped run's state: written when the switch's password prompt goes
/// unanswered, read by `--resume` to finish the switch and commit the bumps.
pub fn resume_file() -> PathBuf {
    home().join(".local/state/preflight-resume.json")
}

/// A run stopped at the switch's authorization, saved so `--resume` can
/// finish it. `bumps` is flattened, so the file is one flat object.
#[derive(Serialize, Deserialize)]
struct ResumeState {
    created: String,
    head: String,
    system: String,
    #[serde(flatten)]
    bumps: deps_commit::Bumps,
    /// The stopped run asked for the Flatpak update, which waits on the
    /// switch; the resume starts it.
    #[serde(default)]
    update_flatpaks: bool,
    #[serde(default)]
    detach_flatpak: bool,
}

/// Restore a stopped run's bumps, keeping only the paths still modified in
/// the checkout: the lock, the re-synced skills, and each vendored pin. Pure
/// so it is testable without git.
fn restored_bumps(bumps: deps_commit::Bumps, changed: impl Fn(&str) -> bool) -> deps_commit::Bumps {
    deps_commit::Bumps {
        lock: bumps.lock && changed(git_sync::LOCK),
        skills: bumps.skills && changed(deps_commit::SKILLS_DIR),
        vendored: bumps.vendored.into_iter().filter(|p| changed(p)).collect(),
    }
}

/// Save a run stopped at the switch's authorization. Best effort: a run is
/// never stopped because its resume file could not be written.
fn write_resume(bumps: &deps_commit::Bumps, system: &str, opts: Options) {
    // Without a HEAD to check it against later, a resume could not be told
    // from a stale one, so none is offered.
    let Some(head) = git_sync::git(FLAKE_DIR, &["rev-parse", "HEAD"]).filter(|h| !h.is_empty())
    else {
        return;
    };
    let state = ResumeState {
        created: crate::output::now_utc(),
        head,
        system: system.to_owned(),
        bumps: bumps.clone(),
        update_flatpaks: opts.update_flatpaks,
        detach_flatpak: opts.detach_flatpak,
    };
    let path = resume_file();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&path, serde_json::to_string(&state).unwrap_or_default());
}

/// Read the stopped run's state. Refused when the file is missing or
/// unparsable, or when the checkout has moved since it was written.
fn load_resume() -> Result<ResumeState, git_sync::Refusal> {
    let path = resume_file();
    let text = std::fs::read_to_string(&path).map_err(|_| git_sync::Refusal {
        code: "NOTHING_TO_RESUME",
        exit: crate::output::Exit::NotFound,
        message: format!("no stopped run to resume ({} not found)", path.display()),
        hint: "preflight".to_owned(),
    })?;
    let state: ResumeState = serde_json::from_str(&text).map_err(|_| git_sync::Refusal {
        code: "NOTHING_TO_RESUME",
        exit: crate::output::Exit::NotFound,
        message: format!(
            "no stopped run to resume ({} is unparsable)",
            path.display()
        ),
        hint: "preflight".to_owned(),
    })?;
    let head = git_sync::git(FLAKE_DIR, &["rev-parse", "HEAD"]).filter(|h| !h.is_empty());
    if head.as_deref() != Some(state.head.as_str()) {
        return Err(git_sync::Refusal {
            code: "RESUME_STALE",
            exit: crate::output::Exit::Conflict,
            message: "the checkout moved since the stopped run; run a fresh preflight".to_owned(),
            hint: "preflight".to_owned(),
        });
    }
    Ok(state)
}

/// Start the Flatpak update, detached, and keep its handle.
///
/// DETACHED, not inline, and not `services.flatpak.update.onActivation`. The
/// declarative spelling blocks activation on an unbounded download -- a browser
/// is ~150 MB, a runtime bump ~250 MB, and the full set measured 4.4 GB at
/// ~0.4 MB/s, roughly three hours. A switch held open for hours, or interrupted
/// part-way, is a worse failure than a Flatpak being a few days old.
///
/// `setsid` without `--fork`: a spawned child is never a process-group
/// leader, so `setsid` calls setsid(2) and execs in place, and the handle we
/// keep is Flatpak's own PID. That buys an exit status for `flatpak_finish`
/// while keeping everything detaching was for: in its own session the update
/// gets neither the terminal's SIGINT nor its SIGHUP, so Ctrl-C, closing the
/// terminal or preflight exiting all leave it running.
fn flatpak_start(r: &mut Runner) {
    let log = flatpak_log();
    if let Some(parent) = log.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let spawned = File::create(&log)
        .and_then(|f| Ok((f.try_clone()?, f)))
        .and_then(|(out, err)| {
            Command::new("setsid")
                .args(["flatpak", "update", "--assumeyes"])
                .stdin(Stdio::null())
                .stdout(out)
                .stderr(err)
                .spawn()
        });
    match spawned {
        Ok(child) => r.flatpak = Some((child, log)),
        Err(e) => r.record("flatpak-update", Outcome::Failed, Some(e.to_string())),
    }
}

/// Follow the Flatpak update to its end, or leave it running.
///
/// Followed only when the run is attended (a human at a terminal) and
/// `--detach-flatpak` is not given: an agent, CI or a pipe gets the old
/// behaviour, a step that records the log path and returns, because none of
/// them should block for hours on a download nobody asked them to wait for.
fn flatpak_finish(r: &mut Runner, opts: Options) {
    let Some((mut child, log)) = r.flatpak.take() else {
        return;
    };
    let shown = log.display().to_string();
    if !r.out.attended || opts.detach_flatpak {
        r.record(
            "flatpak-update",
            Outcome::Ok,
            Some(format!(
                "detached → {shown}   (follow: preflight flatpak watch)"
            )),
        );
        return;
    }

    crate::ui::begin_step(r.out, "flatpak-update", Some("following update"));
    progress::note(
        r.out,
        "following the Flatpak update — Ctrl-C stops following; the update keeps running (resume: preflight flatpak watch)",
    );
    let start = std::time::Instant::now();
    let mut status = None;
    let last = progress::watch_flatpak(r.out, &log, &mut || match child.try_wait() {
        Ok(None) => true,
        Ok(Some(s)) => {
            status = Some(s);
            false
        }
        Err(_) => false,
    });
    let took = progress::elapsed(start.elapsed());
    let tail = last.line.unwrap_or_default();
    match status {
        Some(s) if s.success() => r.record(
            "flatpak-update",
            Outcome::Ok,
            Some(format!("{tail} ({took})")),
        ),
        Some(s) => r.record(
            "flatpak-update",
            Outcome::Failed,
            Some(format!("{s}: {tail} — see {shown}")),
        ),
        None => r.record(
            "flatpak-update",
            Outcome::Failed,
            Some(format!("lost track of the update — see {shown}")),
        ),
    }
}

#[cfg(test)]
mod auth_tests {
    use super::*;
    use crate::output::Format;

    fn runner(privilege: Option<Privilege>) -> Runner {
        Runner {
            out: Out {
                format: Format::Json,
                color: false,
                floor: Level::Error,
                live: false,
                ascii: true,
                attended: false,
                tui: false,
                accessible: false,
            },
            privilege,
            notify: false,
            steps: Vec::new(),
            flatpak: None,
            bumps: deps_commit::Bumps::default(),
            resume_system: None,
            built_system: None,
            gc_deferred: false,
        }
    }

    #[test]
    fn privileged_steps_use_the_selected_helper() {
        for helper in [Privilege::Sudo, Privilege::Doas, Privilege::Run0] {
            let r = runner(Some(helper));
            for program in [
                "nix-collect-garbage",
                "journalctl",
                "nixos-rebuild",
                "rsync",
            ] {
                let cmd = r.privileged(program);
                assert_eq!(cmd.get_program(), helper.name());
                assert_eq!(cmd.get_args().collect::<Vec<_>>(), [program]);
            }
            let rebuild = r.rebuild_command(false, false);
            assert_eq!(rebuild.get_program(), helper.name());
            assert_eq!(
                rebuild.get_args().take(2).collect::<Vec<_>>(),
                ["nixos-rebuild", "switch"]
            );
        }
    }

    #[test]
    fn the_switch_is_bound_to_the_built_system() {
        let r = runner(Some(Privilege::Sudo));
        let cmd = r.switch_command("/nix/store/abc-nixos-system", false);
        assert_eq!(cmd.get_program(), "sudo");
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            [
                "nixos-rebuild",
                "switch",
                "--store-path",
                "/nix/store/abc-nixos-system"
            ]
        );
    }

    #[test]
    fn only_a_system_in_the_store_is_switched_to() {
        assert!(!is_system_closure(Path::new("/tmp/evil")));
        assert!(!is_system_closure(Path::new("/nix/store/abc/../../tmp/x")));
        assert!(!is_system_closure(Path::new(
            "/nix/store/does-not-exist-system"
        )));
    }

    #[test]
    fn dry_build_arguments_are_unprivileged_without_requiring_a_checkout() {
        let cmd = runner(None).rebuild_command(true, true);
        assert_eq!(cmd.get_program(), "nixos-rebuild");
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            [
                "dry-build",
                "--flake",
                &format!(".#{HOST}"),
                "--option",
                "warn-dirty",
                "false",
                "--option",
                "max-silent-time",
                MAX_SILENT_TIME,
                "--show-trace",
                "--verbose"
            ]
        );
        assert_eq!(cmd.get_current_dir(), Some(Path::new(FLAKE_DIR)));
    }

    #[test]
    fn resume_state_round_trips_through_serde() {
        let state = ResumeState {
            created: "2026-12-10T00:00:00Z".to_owned(),
            head: "deadbeef".to_owned(),
            system: "/nix/store/xyz-system".to_owned(),
            bumps: deps_commit::Bumps {
                lock: true,
                vendored: vec!["pkgs/ollama/package.nix".into()],
                skills: false,
            },
            update_flatpaks: true,
            detach_flatpak: false,
        };
        let json = serde_json::to_string(&state).unwrap();
        let back: ResumeState = serde_json::from_str(&json).unwrap();
        assert_eq!(back.created, state.created);
        assert_eq!(back.head, state.head);
        assert_eq!(back.system, state.system);
        assert_eq!(back.bumps, state.bumps);
        assert!(back.update_flatpaks && !back.detach_flatpak);
        // A file from before the Flatpak fields still loads.
        let old: ResumeState = serde_json::from_str(
            r#"{"created":"x","head":"h","system":"/nix/store/s","lock":false,"vendored":[],"skills":false}"#,
        )
        .unwrap();
        assert!(!old.update_flatpaks);
    }

    #[test]
    fn restored_bumps_keeps_only_paths_still_changed() {
        let bumps = deps_commit::Bumps {
            lock: true,
            vendored: vec!["pkgs/a/package.nix".into(), "pkgs/b/package.nix".into()],
            skills: true,
        };
        let restored = restored_bumps(bumps, |p| p != "pkgs/b/package.nix");
        assert!(restored.lock);
        assert!(restored.skills);
        assert_eq!(restored.vendored, ["pkgs/a/package.nix"]);
    }
}
