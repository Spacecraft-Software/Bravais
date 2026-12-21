// SPDX-License-Identifier: GPL-3.0-or-later
//
// Persistent live display and full-screen TUI for `preflight`.
//
// Two surfaces share the same task-list model so the step schedule, ticks,
// progress percentages, and sub-step activity lines are defined once:
//
// 1. Persistent live status bar (default when `Out::live` is true and `--tui`
//    is not set): keeps a bottom status line alive across the entire rebuild
//    with the overall task progress bar (`████░░ 45% [5/11]`), current step
//    spinner, elapsed timer, and the latest sub-step activity (e.g. `building
//    .#ollama …` or nixos-rebuild's `[2/14 built, 12.4 MiB DL]`). When a
//    diagnostic or child output line arrives, the status bar is cleared with
//    `\r\x1b[2K`, the line is printed above it, and the bar immediately redraws
//    on the bottom line.
// 2. Full-screen ratatui TUI (`--tui` or `--format explore`): enters the
//    alternate screen buffer on stderr and renders:
//      - Bottom banner: Steelbore OS host, overall gauge, step counter, elapsed
//        timer, and an unmistakable alert banner whenever an authorization step
//        is waiting on a sudo password or fingerprint scan.
//      - Right / lower task list (responsive to terminal width): every scheduled
//        step with its status icon (`✓` / `[OK]` done, `⠹` / `*` running,
//        `·` pending, `–` skipped, `✗` / `[!]` failed), duration, and detail.
//      - Main log & activity pane: live scrollable output from the running
//        step, sub-step progress (`building .#ollama …`, nix build phases,
//        Flatpak download progress), and preflight/postflight disk reports.
//      - Keybinding bar, just above the gauge: dual CUA + Vim navigation (`↑/↓` or `j/k`,
//        `PgUp/PgDn` or `Ctrl+B/Ctrl+F`, `Home/End` or `g/G`, `Tab` to switch
//        focus, `q`/`Esc`/`Ctrl+C` to abort).
//    When an authorization command (`sudo`, `gitway-add`) needs the real
//    terminal for a password prompt or PAM conversation, `suspend_for_interactive`
//    cleanly leaves the alternate screen and raw mode for the duration of that
//    command (or after `sudo -n true` fails) and resumes the TUI immediately
//    afterwards.

// Rust guideline compliant 2026-05-18

use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufReader, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::ExecutableCommand;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Gauge, List, ListItem, Paragraph};
use ratatui::Terminal;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::output::{Level, Out};
use crate::progress;
use crate::steps::{Options, Outcome};
use crate::term;

/// Redraw cadence for the persistent status bar and TUI event loop.
const UI_TICK: Duration = Duration::from_millis(100);

/// Maximum log lines retained in the TUI scrollback buffer.
const MAX_LOG_LINES: usize = 2000;

/// Status of one task in the rebuild schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Pending,
    Running,
    Done(Outcome),
}

/// One scheduled step in the rebuild checklist.
#[derive(Debug, Clone)]
pub struct TaskEntry {
    pub name: &'static str,
    pub status: TaskStatus,
    pub detail: Option<String>,
    pub started: Option<Instant>,
    pub elapsed: Option<Duration>,
}

/// Shared state between the rebuild runner thread and the UI drawer.
#[expect(
    clippy::struct_excessive_bools,
    reason = "UI state tracks independent toggles for scroll tailing, pane focus, suspension and abort"
)]
#[derive(Debug)]
struct State {
    out: Out,
    started: Instant,
    tick: usize,
    tasks: Vec<TaskEntry>,
    current_step: Option<&'static str>,
    activity: Option<String>,
    sub_progress: Option<u8>,
    auth_waiting: Option<String>,
    logs: VecDeque<String>,
    /// One past the log line at the bottom of the Output pane, while the
    /// view does not follow the tail.
    scroll: usize,
    /// Screen rows of line `scroll - 1` hidden below the pane, so a line
    /// that wraps to more rows than the pane holds can be read from its
    /// first row. Always fewer than that line's rows; 0 at the tail.
    scroll_rows: usize,
    /// Display columns that table rows are panned right by (←/→, h/l).
    hscroll: usize,
    /// Inner width and height of the Output pane at the last frame; the
    /// keys need it to count wrapped rows and to bound the pan. Zero until
    /// the first frame.
    out_size: (usize, usize),
    follow_tail: bool,
    selected_task: usize,
    focus_tasks: bool,
    suspended: bool,
    abort_requested: bool,
    /// Every log line of a TUI run, unbuffered so a crash or a signal
    /// loses nothing; `None` outside the TUI or when it cannot be opened.
    log_file: Option<(PathBuf, File)>,
    /// The `?` panel; while it is open it takes every key but Ctrl+C.
    help: crate::help::Help,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The alternate screen and raw mode are on (the `--tui` view, not suspended).
static TUI_ON: AtomicBool = AtomicBool::new(false);
static STOP_DRAWER: AtomicBool = AtomicBool::new(false);
/// Ctrl+L asked for a full repaint (read and reset by the drawer).
static REDRAW: AtomicBool = AtomicBool::new(false);

/// A wall-clock gap between two frames this long means the process was
/// stopped -- a suspend to RAM, or SIGSTOP. Frames come every [`UI_TICK`].
const STALL_REDRAW: Duration = Duration::from_secs(3);
static STATE: OnceLock<Mutex<Option<State>>> = OnceLock::new();

fn state_lock() -> &'static Mutex<Option<State>> {
    STATE.get_or_init(|| Mutex::new(None))
}

/// Guard that stops the background UI drawer and restores the terminal on drop.
#[derive(Debug)]
pub struct Session {
    drawer: Option<std::thread::JoinHandle<()>>,
    tui: bool,
}

impl Drop for Session {
    fn drop(&mut self) {
        STOP_DRAWER.store(true, Ordering::Release);
        if let Some(h) = self.drawer.take() {
            h.thread().unpark();
            let _ = h.join();
        }
        ACTIVE.store(false, Ordering::Release);
        let failed = state_lock().lock().ok().and_then(|g| {
            g.as_ref().map(|st| {
                let (_, _, pct) = overall_counts(st);
                st.tasks
                    .iter()
                    .any(|t| t.status == TaskStatus::Done(Outcome::Failed))
                    .then_some(pct)
            })
        });
        if let Some(Some(pct)) = failed {
            // Show red for a moment before clearing: the indicator must not
            // outlive the run (skill §2.3), but a failure should be seen.
            term::taskbar(term::Taskbar::Error(pct));
            std::thread::sleep(Duration::from_millis(800));
        }
        term::taskbar_clear();
        let summary = state_lock()
            .lock()
            .ok()
            .and_then(|g| g.as_ref().filter(|_| self.tui).map(exit_summary));
        if self.tui {
            restore_terminal();
        } else {
            progress::clear();
        }
        // The alternate screen takes every line of the run with it, so
        // leave the outcome (and, on a failure, its tail) in the scrollback.
        if let Some(text) = summary {
            let _ = std::io::stderr().lock().write_all(text.as_bytes());
        }
        if let Ok(mut guard) = state_lock().lock() {
            *guard = None;
        }
    }
}

/// Truncate the run log and say when it started, so a stale file from an
/// earlier run is never mistaken for this one. Best effort: a run is never
/// stopped because its log could not be written.
fn open_run_log() -> Option<(PathBuf, File)> {
    let path = crate::steps::run_log();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut f = File::create(&path).ok()?;
    let _ = writeln!(f, "preflight run started {}", crate::output::now_utc());
    Some((path, f))
}

/// Log lines replayed after the TUI closes on a failed step: enough for a
/// nix build error and its trace header, short of flooding the scrollback.
const FAILURE_TAIL_LINES: usize = 40;

/// What the TUI leaves on the normal screen when it closes: one line per
/// task, tagged in text rather than glyph or colour (Standard §18.2.1), and,
/// when a step failed, the end of the log, where the failure is.
fn exit_summary(st: &State) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    let done = st
        .tasks
        .iter()
        .filter(|t| matches!(t.status, TaskStatus::Done(_)))
        .count();
    let _ = writeln!(
        text,
        "preflight: {done}/{} steps in {}",
        st.tasks.len(),
        progress::elapsed(st.started.elapsed())
    );
    for t in &st.tasks {
        let tag = match t.status {
            TaskStatus::Pending => "[----]",
            TaskStatus::Running => "[STOP]",
            TaskStatus::Done(Outcome::Ok) => "[OK]  ",
            TaskStatus::Done(Outcome::Skipped) => "[SKIP]",
            TaskStatus::Done(Outcome::Failed) => "[FAIL]",
        };
        let dur = t
            .elapsed
            .map(|d| format!(" ({})", progress::elapsed(d)))
            .unwrap_or_default();
        let detail = t
            .detail
            .as_deref()
            .map(|d| format!(" -- {d}"))
            .unwrap_or_default();
        let _ = writeln!(text, "  {tag} {}{dur}{detail}", t.name);
    }
    let failed = st
        .tasks
        .iter()
        .any(|t| t.status == TaskStatus::Done(Outcome::Failed));
    if failed && !st.logs.is_empty() {
        let skip = st.logs.len().saturating_sub(FAILURE_TAIL_LINES);
        let _ = writeln!(text, "last {} log lines:", st.logs.len() - skip);
        for l in st.logs.iter().skip(skip) {
            let _ = writeln!(text, "  {l}");
        }
    }
    if let Some((path, _)) = &st.log_file {
        let _ = writeln!(text, "full log: {}", path.display());
    }
    text
}

/// Whether the persistent live bar or full-screen TUI is currently active.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

/// Build the initial task schedule from `opts` so the user sees all planned
/// steps upfront with a real completion ratio.
pub(crate) fn planned_tasks(opts: Options<'_>) -> Vec<TaskEntry> {
    let mut names: Vec<&'static str> = Vec::with_capacity(14);
    if opts.sync || !opts.no_update {
        names.push("gitway-add");
    }
    names.push("git-sync");
    if !opts.no_update {
        // Fetched just before the update it authenticates.
        names.push("github-token");
    }
    names.push("flake-update");
    if !opts.no_update && !opts.skills_only {
        names.push("antigravity");
    }
    if opts.update_vendored {
        names.push("update-vendored");
        if !opts.dry {
            // Which pin files the update changed; recorded right after it.
            names.push("vendored-pins");
        }
    }
    names.push("build-scratch");
    if !opts.dry {
        // Non-dry runs build the closure unprivileged, authorize the switch,
        // then switch: three steps where a dry run has one.
        names.push("nixos-build");
        names.push("authorize");
    }
    names.push("nixos-rebuild");
    if !opts.dry && !opts.skills_only {
        // After the switch: the sources are kept first, then garbage is
        // collected (before the build instead when /nix is low; the task is
        // the same either way).
        names.push("keep-sources");
    }
    names.push("garbage-collect");
    if !opts.no_gc && !opts.dry && !opts.skills_only {
        names.push("journal-vacuum");
    }
    if !opts.dry && !opts.skills_only {
        names.push("mirror-etc-nixos");
        names.push("mcpctl");
    }
    names.push("deps-commit");
    if opts.check_appimages && !opts.skills_only {
        names.push("appimage-check");
        if opts.update_appimages && !opts.dry {
            names.push("appimage-update");
        }
    }
    if opts.update_flatpaks {
        names.push("flatpak-update");
    }
    names
        .into_iter()
        .map(|name| TaskEntry {
            name,
            status: TaskStatus::Pending,
            detail: None,
            started: None,
            elapsed: None,
        })
        .collect()
}

/// Start the UI session for a rebuild run. Returns `None` when the run is
/// neither live nor TUI (e.g. `--json`, piped, CI, or `--accessible`).
pub fn start(out: Out, opts: Options<'_>) -> Option<Session> {
    if !out.live && !out.tui {
        return None;
    }

    let log_file = out.tui.then(open_run_log).flatten();
    let help = crate::help::Help::new(
        crate::help::flags(&crate::cli_command()),
        crate::help::RunFacts::from_process(
            log_file.as_ref().map(|(p, _)| p.display().to_string()),
            out.ascii,
        ),
    );
    let st = State {
        out,
        started: Instant::now(),
        tick: 0,
        tasks: planned_tasks(opts),
        current_step: None,
        activity: None,
        sub_progress: None,
        auth_waiting: None,
        logs: VecDeque::with_capacity(256),
        scroll: 0,
        scroll_rows: 0,
        hscroll: 0,
        out_size: (0, 0),
        follow_tail: true,
        selected_task: 0,
        focus_tasks: true,
        suspended: false,
        abort_requested: false,
        log_file,
        help,
    };

    if let Ok(mut guard) = state_lock().lock() {
        *guard = Some(st);
    }

    STOP_DRAWER.store(false, Ordering::Release);
    ACTIVE.store(true, Ordering::Release);

    let tui = out.tui;
    install_panic_hook();
    if tui {
        enter_terminal();
    }

    let drawer = std::thread::Builder::new()
        .name("preflight-ui".into())
        .spawn(move || {
            if tui {
                tui_loop();
            } else {
                bar_loop();
            }
        })
        .ok();

    Some(Session { drawer, tui })
}

/// Restore before the panic message prints, so it lands on a sane terminal:
/// keyboard flags popped, progress cleared, and -- in the TUI -- the
/// alternate screen left.
fn install_panic_hook() {
    static HOOK_ONCE: OnceLock<()> = OnceLock::new();
    HOOK_ONCE.get_or_init(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            term::restore();
            if TUI_ON.load(Ordering::Acquire) {
                restore_terminal();
            }
            prev(info);
        }));
    });
}

/// Raw mode, then the alternate screen, then the kitty keyboard flags -- the
/// flags last because each screen keeps its own stack (keyboard rule 1).
///
/// Under [`term::raw_entry`], so a signal's teardown either sees `TUI_ON`
/// and leaves all of it, or runs first and raw mode is never turned on.
fn enter_terminal() {
    term::raw_entry(|| {
        let _ = enable_raw_mode();
        let _ = std::io::stderr().execute(EnterAlternateScreen);
        term::keyboard_push();
        TUI_ON.store(true, Ordering::Release);
    });
}

/// The reverse of [`enter_terminal`]: pop the flags while still on the
/// alternate screen, then leave it, then leave raw mode.
fn restore_terminal() {
    TUI_ON.store(false, Ordering::Release);
    term::keyboard_pop();
    let _ = std::io::stderr().execute(LeaveAlternateScreen);
    let _ = disable_raw_mode();
}

/// First half of the SIGINT / SIGTERM / SIGHUP teardown: stop the drawer and
/// give it one tick to leave its loop, so it cannot draw a frame (or re-send
/// the progress indicator) after the terminal has been restored.
pub fn quiesce_for_signal() {
    if active() {
        STOP_DRAWER.store(true, Ordering::Release);
        std::thread::sleep(UI_TICK + Duration::from_millis(50));
    }
}

/// Second half, run by `term`'s signal thread after it has popped the
/// keyboard flags and cleared the progress indicator.
pub fn restore_after_signal() {
    if TUI_ON.load(Ordering::Acquire) {
        restore_terminal();
        // The drawer's `Terminal` may not have been dropped (and so not have
        // shown the cursor) before the process dies of the signal.
        let _ = std::io::stderr().execute(crossterm::cursor::Show);
        print_summary_now();
    } else if active() {
        progress::clear();
    }
}

/// Insert a task row at `pos`, keeping the highlight on the task it was on:
/// a row inserted at or above the selection pushes that task down one row,
/// and `y` would otherwise copy its neighbour.
fn insert_task(st: &mut State, pos: usize, entry: TaskEntry) {
    if pos <= st.selected_task && st.selected_task < st.tasks.len() {
        st.selected_task += 1;
    }
    st.tasks.insert(pos, entry);
}

/// Mark `name` as the currently running step. Inserts it into the task list if
/// it was not part of the static schedule (e.g. a dynamic AI tool step or
/// on-demand `disk-reclaim`).
pub fn begin_step(out: Out, name: &'static str, detail: Option<&str>) {
    out.announce(&match detail {
        Some(d) => format!("starting {name} ({d}) …"),
        None => format!("starting {name} …"),
    });
    if !active() {
        return;
    }
    if let Ok(mut guard) = state_lock().lock() {
        if let Some(st) = guard.as_mut() {
            let now = Instant::now();
            let idx = if let Some(i) = st.tasks.iter().position(|t| t.name == name) {
                st.tasks[i].status = TaskStatus::Running;
                st.tasks[i].started = Some(now);
                if let Some(d) = detail {
                    st.tasks[i].detail = Some(d.to_owned());
                }
                i
            } else {
                let pos = st
                    .current_step
                    .and_then(|cur| st.tasks.iter().position(|t| t.name == cur))
                    .map_or(st.tasks.len(), |i| i + 1);
                insert_task(
                    st,
                    pos,
                    TaskEntry {
                        name,
                        status: TaskStatus::Running,
                        detail: detail.map(ToOwned::to_owned),
                        started: Some(now),
                        elapsed: None,
                    },
                );
                pos
            };
            st.current_step = Some(name);
            st.activity = detail.map(ToOwned::to_owned);
            st.sub_progress = None;
            if st.follow_tail {
                st.selected_task = idx;
            }
        }
    }
}

/// Record the completion of step `name` in the task list.
pub fn finish_step(name: &'static str, outcome: Outcome, detail: Option<&str>) {
    if !active() {
        return;
    }
    if let Ok(mut guard) = state_lock().lock() {
        if let Some(st) = guard.as_mut() {
            let canonical = match name {
                "mcpctl-deploy" | "mcpctl-drift" => "mcpctl",
                other => other,
            };
            if let Some(t) = st
                .tasks
                .iter_mut()
                .find(|t| t.name == name || t.name == canonical)
            {
                t.name = name;
                t.status = TaskStatus::Done(outcome);
                t.elapsed = t.started.map(|s| s.elapsed());
                if let Some(d) = detail {
                    t.detail = Some(d.to_owned());
                }
            } else {
                // An unscheduled step lands where it ran -- ahead of the first
                // task still pending -- not at the bottom after work that has
                // not started yet.
                let pos = st
                    .tasks
                    .iter()
                    .position(|t| t.status == TaskStatus::Pending)
                    .unwrap_or(st.tasks.len());
                insert_task(
                    st,
                    pos,
                    TaskEntry {
                        name,
                        status: TaskStatus::Done(outcome),
                        detail: detail.map(ToOwned::to_owned),
                        started: None,
                        elapsed: None,
                    },
                );
            }
            if st.current_step == Some(name) || st.current_step == Some(canonical) {
                st.current_step = None;
                st.activity = None;
                st.sub_progress = None;
            }
        }
    }
}

/// Run `f` while displaying `label` as the current sub-step activity.
pub fn with_label<T>(label: &str, f: impl FnOnce() -> T) -> T {
    set_progress(None, Some(label.to_owned()));
    let v = f();
    set_progress(None, None);
    v
}

/// Update the sub-step percentage and/or activity text on the live display.
pub fn set_progress(pct: Option<u8>, activity: Option<String>) {
    if !active() {
        return;
    }
    if let Ok(mut guard) = state_lock().lock() {
        if let Some(st) = guard.as_mut() {
            st.sub_progress = pct;
            st.activity = activity;
        }
    }
}

/// Set or clear the authorization-waiting banner (`notify::AuthWatch`).
pub fn set_auth_waiting(msg: Option<String>) {
    if !active() {
        return;
    }
    if let Ok(mut guard) = state_lock().lock() {
        if let Some(st) = guard.as_mut() {
            st.auth_waiting = msg;
        }
    }
}

/// Route a diagnostic line from `Out::say` through the active display so it
/// never collides with the bottom status bar or corrupts the TUI grid.
pub fn emit(_level: Level, colored: &str, plain: &str) -> bool {
    if !active() {
        return false;
    }
    let Ok(mut guard) = state_lock().lock() else {
        return false;
    };
    let Some(st) = guard.as_mut() else {
        return false;
    };
    if st.out.tui {
        push_log(st, plain);
        if st.suspended {
            let mut err = std::io::stderr().lock();
            let _ = writeln!(err, "{colored}");
        }
        true
    } else {
        let mut err = std::io::stderr().lock();
        let _ = writeln!(err, "\r\x1b[2K{colored}");
        let bar = render_bar_line(st);
        drop(guard);
        progress::draw(&bar);
        true
    }
}

/// Route a multi-line text block (such as the disk report) through the active
/// display.
pub fn emit_block(text: &str) -> bool {
    if !active() {
        return false;
    }
    let Ok(mut guard) = state_lock().lock() else {
        return false;
    };
    let Some(st) = guard.as_mut() else {
        return false;
    };
    if st.out.tui {
        for line in text.lines() {
            push_log(st, line);
        }
        if st.suspended {
            let mut err = std::io::stderr().lock();
            let _ = write!(err, "{text}");
        }
        true
    } else {
        let mut err = std::io::stderr().lock();
        let _ = write!(err, "\r\x1b[2K{text}");
        let bar = render_bar_line(st);
        drop(guard);
        progress::draw(&bar);
        true
    }
}

fn push_log(st: &mut State, line: &str) {
    let clean = strip_osc_and_csi(line);
    if clean.trim().is_empty() && st.logs.back().is_some_and(String::is_empty) {
        return;
    }
    if let Some((_, f)) = st.log_file.as_mut() {
        let _ = writeln!(f, "{clean}");
    }
    if st.logs.len() >= MAX_LOG_LINES {
        st.logs.pop_front();
    }
    st.logs.push_back(clean);
    if st.follow_tail {
        st.scroll = st.logs.len();
    }
}

/// Temporarily suspend the live bar or TUI while an interactive command
/// (`sudo`, `gitway-add`) talks directly to the user's terminal.
pub fn suspend_for<T>(f: impl FnOnce() -> T) -> T {
    if !active() {
        return f();
    }
    let is_tui = state_lock()
        .lock()
        .ok()
        .and_then(|mut g| {
            let st = g.as_mut()?;
            st.suspended = true;
            Some(st.out.tui)
        })
        .unwrap_or(false);

    if is_tui {
        restore_terminal();
    } else {
        progress::clear();
    }

    let out = f();

    if is_tui {
        enter_terminal();
        // The alternate screen comes back blank, but ratatui still holds the
        // last frame and would draw only the cells that changed since: no
        // borders, no finished tasks. The stall repaint misses a short
        // prompt (a 2 s password before the switch), so always repaint here,
        // before the drawer is let back in.
        REDRAW.store(true, Ordering::Release);
    }
    if let Ok(mut g) = state_lock().lock() {
        if let Some(st) = g.as_mut() {
            st.suspended = false;
        }
    }
    out
}

/// Run a child command while keeping the persistent status bar or TUI alive:
///
/// - When `interactive_auth` is true (`sudo`, `gitway-add`) and credentials are
///   not already cached (`sudo -n true` fails), we suspend the TUI / clear the
///   status bar while `sudo -v` (or the command itself) authenticates on the
///   real terminal, with `AuthWatch` firing notifications if it waits on the
///   user.
/// - Once authenticated (or for any non-auth command), when the UI is active we
///   pipe the child's stdout and stderr line-by-line into the log pane / above
///   the persistent status bar, extracting live sub-step progress (`building
///   .#ollama …`, nix `[3/15 built]`, download rates) onto the activity bar.
pub fn run_logged(
    cmd: &mut Command,
    auth_label: Option<(&str, &str)>,
    notify_enabled: bool,
    limit: Option<Duration>,
) -> std::io::Result<ExitStatus> {
    run_guarded(
        cmd,
        auth_label,
        notify_enabled,
        Guard { limit, watch: None },
    )
    .map(|(s, _)| s)
}

/// Polled every [`crate::scratch::WATCH_EVERY`] while a child runs; a reason
/// stops the child ([`stop_child`]) and is handed back to the caller.
pub type Watch<'a> = &'a dyn Fn() -> Option<String>;

/// What may end a child early: a time limit, a watchdog, or neither.
#[derive(Clone, Copy, Default)]
pub struct Guard<'a> {
    pub limit: Option<Duration>,
    pub watch: Option<Watch<'a>>,
}

impl Guard<'_> {
    const fn is_none(&self) -> bool {
        self.limit.is_none() && self.watch.is_none()
    }
}

/// [`run_logged`] that also reports why a watchdog stopped the child: the
/// status, and the watchdog's reason when it fired.
pub fn run_guarded(
    cmd: &mut Command,
    auth_label: Option<(&str, &str)>,
    notify_enabled: bool,
    guard: Guard<'_>,
) -> std::io::Result<(ExitStatus, Option<String>)> {
    let wait = |cmd: &mut Command| -> std::io::Result<(ExitStatus, Option<String>)> {
        if guard.is_none() {
            cmd.status().map(|s| (s, None))
        } else {
            wait_guarded(cmd.spawn()?, guard)
        }
    };
    if !active() {
        let _watch = auth_label
            .map(|(step, detail)| crate::notify::AuthWatch::start(step, detail, notify_enabled));
        return wait(cmd);
    }

    // If this command requires interactive credentials (`sudo` or `gitway-add`),
    // ensure any terminal prompt has direct access to `/dev/tty`.
    if let Some((step, detail)) = auth_label {
        if step == "sudo" {
            if !sudo_cached() {
                if std::io::stdin().is_terminal() {
                    let auth_ok = suspend_for(|| {
                        let _watch = crate::notify::AuthWatch::start(step, detail, notify_enabled);
                        Command::new("sudo")
                            .arg("-v")
                            .status()
                            .is_ok_and(|s| s.success())
                    });
                    if !auth_ok {
                        // Never fall through to the command: it would prompt
                        // a second time and, unanswered, fail the switch even
                        // though nothing was wrong with the tree.
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::PermissionDenied,
                            "no answer to the password prompt",
                        ));
                    }
                } else {
                    // A `sudo` that is not cached and cannot prompt would
                    // block on an invisible prompt; refuse instead of hanging.
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "sudo needs a password and no terminal is attached",
                    ));
                }
            }
        } else {
            // Other privilege helpers and `gitway-add` use their own prompt
            // mechanisms. Run the actual command with the display suspended;
            // do not insert an extra authentication or timestamp refresh.
            return suspend_for(|| {
                let _watch = crate::notify::AuthWatch::start(step, detail, notify_enabled);
                wait(cmd)
            });
        }
    }

    let _watch = auth_label
        .map(|(step, detail)| crate::notify::AuthWatch::start(step, detail, notify_enabled));

    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    let out_pipe = child.stdout.take();
    let err_pipe = child.stderr.take();

    std::thread::scope(|s| {
        if let Some(p) = out_pipe {
            s.spawn(move || forward_stream(p));
        }
        if let Some(p) = err_pipe {
            s.spawn(move || forward_stream(p));
        }
        if guard.is_none() {
            child.wait().map(|s| (s, None))
        } else {
            wait_guarded(child, guard)
        }
    })
}

fn sudo_cached() -> bool {
    Command::new("sudo")
        .args(["-n", "true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// How long a child stopped by a watchdog gets after SIGINT before SIGTERM,
/// and after SIGTERM before it is killed outright. Nix cleans up its build
/// directories on SIGINT, which takes a moment on a slow drive.
const STOP_GRACE: Duration = Duration::from_secs(20);

fn wait_guarded(
    mut child: std::process::Child,
    guard: Guard<'_>,
) -> std::io::Result<(ExitStatus, Option<String>)> {
    let start = Instant::now();
    let mut last_watch = Instant::now();
    // The watchdog's reason, when it fired, and whether SIGTERM followed.
    let mut fired: Option<(String, Instant)> = None;
    let mut termed = false;
    // Set once the child refuses our signals (`doas` runs it as root): stop
    // escalating and wait; Nix's max-silent-time ends a build that hangs.
    let mut unsignalable = false;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok((status, fired.map(|(why, _)| why)));
        }
        if guard.limit.is_some_and(|max| start.elapsed() >= max) || abort_requested() {
            let _ = child.kill();
            return child.wait().map(|s| (s, fired.map(|(why, _)| why)));
        }
        match &fired {
            None => {
                if let Some(watch) = guard.watch {
                    if last_watch.elapsed() >= crate::scratch::WATCH_EVERY {
                        last_watch = Instant::now();
                        if let Some(why) = watch() {
                            unsignalable = !stop_child(&child, rustix::process::Signal::INT);
                            fired = Some((why, Instant::now()));
                        }
                    }
                }
            }
            Some(_) if unsignalable => {}
            Some((_, at)) => {
                let since = at.elapsed();
                if since >= STOP_GRACE * 2 {
                    unsignalable = child.kill().is_err();
                } else if since >= STOP_GRACE && !termed {
                    termed = true;
                    unsignalable = !stop_child(&child, rustix::process::Signal::TERM);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Ask a child to stop the way a terminal would: SIGINT first, so `sudo`
/// relays it to `nixos-rebuild` and Nix cleans up its build. Only the child
/// is ever signalled, never a process group (which could be an agent
/// harness's). `false` when the child refuses: `doas` runs the command with
/// root's real uid, so it cannot be signalled from here at all.
fn stop_child(child: &std::process::Child, sig: rustix::process::Signal) -> bool {
    use rustix::process::{kill_process, Pid};
    kill_process(Pid::from_child(child), sig).is_ok()
}

fn abort_requested() -> bool {
    state_lock()
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|st| st.abort_requested))
        .unwrap_or(false)
}

/// Read lines (split on `\n` or `\r`) from a child stream, updating the live
/// activity indicator and printing non-ephemeral lines above the status bar
/// (or into the TUI log pane).
/// Final bytes of the CSI sequences that move the cursor back over what was
/// just written -- column (`G`), position (`H`, `f`), back (`D`), up (`A`),
/// previous line (`F`). A program that redraws a spinner or progress line
/// with them, instead of with `\r`, is overwriting the same line: the text
/// before one is a frame, not a line of output. Clack, which opencode's
/// upgrader uses, redraws with `ESC[999D` + `ESC[J`; with only `\r` and `\n`
/// as boundaries every frame was appended to one line that filled the TUI.
/// Erase codes alone (`K`, `J`) are not boundaries: `text ESC[K` + newline
/// is an ordinary line. Whether one of these really goes back depends on its
/// parameters; see [`returns_over_text`].
const REDRAW_FINALS: &[u8] = b"GHfDAF";

/// Whether the cursor sequence `ESC [ params final` moves back over the
/// `written` columns of text before it (a redraw), rather than forward,
/// which is padding: `package ESC[20G failed` lays the two words out in
/// columns and overwrites nothing. Column and position moves go back only
/// to column 1; a cursor-back count must reach the start of the text; a
/// move up is always a redraw of an earlier line.
fn returns_over_text(params: &[u8], fin: u8, written: usize) -> bool {
    let nums: Vec<usize> = params
        .split(|&c| c == b';')
        .map(|p| {
            std::str::from_utf8(p)
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0)
        })
        .collect();
    let arg = |i: usize| nums.get(i).copied().filter(|&n| n > 0).unwrap_or(1);
    match fin {
        b'G' => arg(0) <= 1,
        b'H' | b'f' => arg(1) <= 1,
        b'D' => arg(0) >= written,
        _ => true,
    }
}

/// One segment of a child's output: the bytes up to a newline, a carriage
/// return or a cursor-repositioning CSI sequence, and whether it ended in one
/// of the last two (a redraw frame, shown as activity but never logged).
/// `None` at end of stream with nothing pending.
fn next_segment(reader: &mut impl Read, buf: &mut Vec<u8>) -> Option<bool> {
    buf.clear();
    let mut byte = [0u8; 1];
    // 0: plain text, 1: after ESC, 2: inside a CSI sequence.
    let mut esc = 0u8;
    loop {
        match reader.read(&mut byte) {
            Ok(0) => return (!buf.is_empty()).then_some(false),
            Ok(_) => {
                let b = byte[0];
                match esc {
                    1 => {
                        esc = if b == b'[' { 2 } else { 0 };
                        buf.push(b);
                        continue;
                    }
                    2 => {
                        if (0x40..=0x7e).contains(&b) {
                            esc = 0;
                            if REDRAW_FINALS.contains(&b) {
                                // Drop the sequence itself. If it goes back
                                // over the text, that text is the frame
                                // being overwritten; if it goes forward, it
                                // was padding, kept as one space.
                                let at = buf.iter().rposition(|&c| c == 0x1b).unwrap_or(0);
                                let params = buf.get(at + 2..).unwrap_or_default().to_vec();
                                buf.truncate(at);
                                let written = strip_osc_and_csi(&String::from_utf8_lossy(buf))
                                    .chars()
                                    .count();
                                if returns_over_text(&params, b, written) {
                                    return Some(true);
                                }
                                buf.push(b' ');
                                continue;
                            }
                        }
                        buf.push(b);
                        continue;
                    }
                    _ => {}
                }
                match b {
                    0x1b => {
                        esc = 1;
                        buf.push(b);
                    }
                    b'\n' => return Some(false),
                    b'\r' => return Some(true),
                    _ => buf.push(b),
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return (!buf.is_empty()).then_some(false),
        }
    }
}

fn forward_stream(pipe: impl Read) {
    let mut reader = BufReader::new(pipe);
    let mut buf = Vec::with_capacity(256);
    while let Some(ended_with_cr) = next_segment(&mut reader, &mut buf) {
        let raw = String::from_utf8_lossy(&buf);
        let clean = strip_osc_and_csi(&raw);
        let trimmed = clean.trim();
        if trimmed.is_empty() {
            continue;
        }

        update_activity_from_line(trimmed);

        // Ephemeral carriage-return redraws update the activity bar without
        // flooding the scrollback log.
        if ended_with_cr {
            continue;
        }

        let Ok(mut guard) = state_lock().lock() else {
            continue;
        };
        let Some(st) = guard.as_mut() else {
            continue;
        };
        if st.out.tui {
            push_log(st, trimmed);
        } else if !st.suspended {
            let mut err = std::io::stderr().lock();
            let _ = writeln!(err, "\r\x1b[2K{raw}");
            let bar = render_bar_line(st);
            drop(guard);
            progress::draw(&bar);
        }
    }
}

fn update_activity_from_line(line: &str) {
    let pct = extract_fraction_percent(line);
    let Ok(mut guard) = state_lock().lock() else {
        return;
    };
    let Some(st) = guard.as_mut() else {
        return;
    };
    if let Some(p) = pct {
        st.sub_progress = Some(p);
    }
    let short: String = line.chars().take(72).collect();
    st.activity = Some(short);
}

/// Parse `[3/15 ...]` or `24%` from a child output line when present.
fn extract_fraction_percent(line: &str) -> Option<u8> {
    if let Some(open) = line.find('[') {
        let rest = &line[open + 1..];
        let token = rest.split([']', ' ', ',']).next()?;
        if let Some((a, b)) = token.split_once('/') {
            let done: u64 = a.parse().ok()?;
            let total: u64 = b.parse().ok()?;
            if total > 0 && done <= total {
                return u8::try_from((done * 100) / total).ok();
            }
        }
    }
    None
}

fn strip_osc_and_csi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    let _ = chars.next();
                    for ch in chars.by_ref() {
                        if ('@'..='~').contains(&ch) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    let _ = chars.next();
                    for ch in chars.by_ref() {
                        if ch == '\x07' {
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

/// Overall task progress: `(done_count, total_count, percent_0_to_100)`.
fn overall_counts(st: &State) -> (usize, usize, u8) {
    let total = st.tasks.len().max(1);
    let done = st
        .tasks
        .iter()
        .filter(|t| matches!(t.status, TaskStatus::Done(_)))
        .count();
    let sub_share = usize::from(st.sub_progress.unwrap_or(0).min(100));
    let num = done * 100
        + if st.current_step.is_some() {
            sub_share
        } else {
            0
        };
    let pct = u8::try_from((num / total).min(100)).unwrap_or(100);
    (done, total, pct)
}

fn render_bar_line(st: &State) -> String {
    let spin = progress::spinner(st.out.ascii, st.tick);
    let (done, total, pct) = overall_counts(st);
    let bar = progress::bar_with(st.out.ascii, pct, 16);
    let took = progress::elapsed(st.started.elapsed());
    if let Some(ref auth) = st.auth_waiting {
        return format!("{spin} [{done}/{total}] {auth}  ({took})");
    }
    let step = st.current_step.unwrap_or("preflight");
    let step_elapsed = st
        .tasks
        .iter()
        .find(|t| Some(t.name) == st.current_step)
        .and_then(|t| t.started)
        .map_or_else(|| took.clone(), |s| progress::elapsed(s.elapsed()));
    match st.activity.as_deref() {
        Some(act) if !act.is_empty() && act != step => {
            format!(
                "{spin} {bar} {pct:>3}% [{done}/{total}] {step} ({step_elapsed}): {act}  [{took}]"
            )
        }
        _ => format!("{spin} {bar} {pct:>3}% [{done}/{total}] {step} ({step_elapsed})  [{took}]"),
    }
}

/// Mirror the overall gauge into the terminal's tab (OSC 9;4), shown as
/// paused while a password or fingerprint prompt waits on the user.
fn report_taskbar(st: &State) {
    let (_, _, pct) = overall_counts(st);
    term::taskbar(if st.auth_waiting.is_some() {
        term::Taskbar::Paused(pct)
    } else {
        term::Taskbar::Normal(pct)
    });
}

fn bar_loop() {
    while !STOP_DRAWER.load(Ordering::Acquire) {
        let line = state_lock().lock().ok().and_then(|mut g| {
            let st = g.as_mut()?;
            if st.suspended {
                return None;
            }
            st.tick = st.tick.wrapping_add(1);
            report_taskbar(st);
            Some(render_bar_line(st))
        });
        if let Some(l) = line {
            progress::draw(&l);
        }
        std::thread::park_timeout(UI_TICK);
    }
    progress::clear();
}

/// Steelbore Modern role-token palette for ratatui (`steelbore-color-palette`
/// §11.1, with `NO_COLOR` / mono fallback to 4-bit ANSI).
struct Palette {
    fg: Color,
    accent: Color,
    structure: Color,
    success: Color,
    error: Color,
    warning: Color,
    focus: Color,
    /// The theme's canvas, painted under the full-screen TUI on a truecolor
    /// terminal only (`Active::canvas`); `None` leaves the terminal's own.
    canvas: Option<Color>,
}

use crate::theme::Role;

impl Palette {
    fn for_out(out: Out) -> Self {
        if !out.color {
            return Self {
                fg: Color::Reset,
                accent: Color::Cyan,
                structure: Color::Blue,
                success: Color::Green,
                error: Color::Red,
                warning: Color::Yellow,
                focus: Color::Green,
                canvas: None,
            };
        }
        // Role tokens of the resolved theme (Standard §11.6); see theme.rs.
        Self {
            fg: themed(Role::Foreground),
            accent: themed(Role::Accent),
            structure: themed(Role::Structure),
            success: themed(Role::Success),
            error: themed(Role::Error),
            warning: themed(Role::Warning),
            focus: themed(Role::Focus), // Acid Lime in Modern (§18 focus indicator)
            canvas: crate::theme::active()
                .canvas()
                .map(|(r, g, b)| Color::Rgb(r, g, b)),
        }
    }
}

/// A ratatui colour for a role at the terminal's depth; under `steelbore-mono`
/// or a 4-bit terminal, the terminal's own slot for it.
fn themed(role: crate::theme::Role) -> Color {
    use crate::theme::Depth;
    let a = crate::theme::active();
    match (a.rgb(role), a.depth) {
        (Some((r, g, b)), Depth::True) => Color::Rgb(r, g, b),
        (Some(rgb), Depth::Indexed) => Color::Indexed(crate::theme::nearest_256(rgb)),
        _ => match role {
            Role::Background | Role::Foreground => Color::Reset,
            Role::Accent => Color::White,
            Role::Structure => Color::Blue,
            Role::Success | Role::Focus => Color::Green,
            Role::Error => Color::Red,
            Role::Warning => Color::Yellow,
        },
    }
}

fn tui_loop() {
    let Ok(mut terminal) = Terminal::new(CrosstermBackend::new(std::io::stderr())) else {
        return;
    };
    let _ = terminal.clear();
    replay_typeahead();
    let mut last_frame = std::time::SystemTime::now();

    while !STOP_DRAWER.load(Ordering::Acquire) {
        let is_suspended = state_lock()
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.suspended))
            .unwrap_or(false);
        if is_suspended {
            std::thread::park_timeout(UI_TICK);
            continue;
        }

        // ratatui redraws only the cells it believes changed. When the
        // screen is repainted behind its back -- a terminal or Zellij
        // redrawing after the laptop resumed, a resize -- the rest stays
        // blank or stale until it changes, so repaint everything then, and
        // on Ctrl+L. SystemTime, not Instant: the monotonic clock stops
        // while the machine sleeps, so only the wall clock shows the gap.
        let now = std::time::SystemTime::now();
        let mut full = now.duration_since(last_frame).unwrap_or_default() > STALL_REDRAW;
        last_frame = now;

        if event::poll(UI_TICK).unwrap_or(false) {
            match event::read() {
                Ok(Event::Key(key)) => {
                    if key.kind == KeyEventKind::Press && handle_key(key.code, key.modifiers) {
                        interrupt_run();
                    }
                }
                Ok(Event::Resize(..)) => full = true,
                _ => {}
            }
        }
        if REDRAW.swap(false, Ordering::AcqRel) {
            full = true;
        }
        if full {
            let _ = terminal.clear();
        }

        if let Ok(mut guard) = state_lock().lock() {
            if let Some(st) = guard.as_mut() {
                st.tick = st.tick.wrapping_add(1);
                report_taskbar(st);
                let _ = terminal.draw(|f| draw_tui(f, st));
            }
        }
    }
}

/// Print the exit summary on the way out of an interrupted run, which needs
/// its summary and log path most. `try_lock`: the signal can land while the
/// runner holds the state, and the summary is not worth hanging the exit for.
fn print_summary_now() {
    let summary = state_lock()
        .try_lock()
        .ok()
        .and_then(|g| g.as_ref().map(exit_summary));
    if let Some(text) = summary {
        let _ = std::io::stderr().lock().write_all(text.as_bytes());
    }
}

/// Abort the run the way Ctrl-C does at a plain terminal.
///
/// Raw mode turns Ctrl-C into a key, so the terminal no longer interrupts
/// anything, and most steps block in `wait()` on a child that never sees the
/// abort flag. So deliver what the terminal would have: SIGINT to our process
/// group. The running child (nix, nixos-rebuild, sudo relaying to its command)
/// stops as it would at a plain prompt; the detached Flatpak update has its own
/// session and keeps going. Preflight itself dies of the signal through
/// `term`'s handler, which restores the terminal and prints the exit summary.
fn interrupt_run() {
    use rustix::process::{kill_current_process_group, Signal};
    let handled = term::signal_thread_installed();
    if !handled {
        // No handler (the kernel console): SIGINT's default action ends the
        // process at once, so put the terminal back, and leave the summary
        // the handler would have printed, first.
        restore_terminal();
        print_summary_now();
    }
    if kill_current_process_group(Signal::INT).is_ok() {
        // The handler ends the process on its own schedule; a frame drawn
        // after its restore would leave the terminal raw, so wait for it.
        loop {
            std::thread::park();
        }
    }
    if !handled {
        // Nothing was delivered and the TUI is already gone.
        std::process::exit(130);
    }
    // Delivery failed with the TUI still up: the abort flag alone remains,
    // which still stops a step that runs under a time limit.
}

/// Feed the keys typed while the startup probe owned the terminal to
/// [`handle_key`], so a `q` pressed in the first instant is not lost. The
/// probe ran before raw mode and the kitty flags, so these are legacy
/// encodings: plain bytes, control codes and the common `CSI` / `SS3` keys.
fn replay_typeahead() {
    for (code, mods) in legacy_keys(&term::take_typeahead()) {
        if handle_key(code, mods) {
            interrupt_run();
        }
    }
}

/// Decode legacy key bytes. Anything not recognised is skipped.
fn legacy_keys(bytes: &[u8]) -> Vec<(KeyCode, KeyModifiers)> {
    let mut keys = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        i += 1;
        let key = match b {
            0x1b => match (bytes.get(i), bytes.get(i + 1), bytes.get(i + 2)) {
                (Some(b'[' | b'O'), Some(&f), _) if f.is_ascii_uppercase() => {
                    i += 2;
                    match f {
                        b'A' => Some(KeyCode::Up),
                        b'B' => Some(KeyCode::Down),
                        b'H' => Some(KeyCode::Home),
                        b'F' => Some(KeyCode::End),
                        _ => None,
                    }
                }
                // Any other SS3 key (the keypad in application mode sends
                // ESC O p..y), or one cut off by the end: skip it, never read
                // its final byte as a key of its own.
                (Some(b'O'), ..) => {
                    i = (i + 2).min(bytes.len());
                    None
                }
                // GNU Screen and the Linux console send Home and End as these.
                (Some(b'['), Some(&n @ (b'1' | b'4')), Some(b'~')) => {
                    i += 3;
                    Some(if n == b'1' {
                        KeyCode::Home
                    } else {
                        KeyCode::End
                    })
                }
                (Some(b'['), Some(&n @ (b'5' | b'6')), Some(b'~')) => {
                    i += 3;
                    Some(if n == b'5' {
                        KeyCode::PageUp
                    } else {
                        KeyCode::PageDown
                    })
                }
                (Some(b'['), ..) => {
                    // Some other CSI key: skip through its final byte.
                    i += 1;
                    while bytes.get(i).is_some_and(|c| !(0x40..=0x7e).contains(c)) {
                        i += 1;
                    }
                    i += 1;
                    None
                }
                // Alt+key in a terminal that sends it as ESC + key: one key
                // with ALT, as crossterm reports it live, never Esc (abort)
                // followed by the key.
                (Some(&c @ 0x20..=0x7e), ..) => {
                    i += 1;
                    keys.push((KeyCode::Char(char::from(c)), KeyModifiers::ALT));
                    None
                }
                _ => Some(KeyCode::Esc),
            },
            b'\t' => Some(KeyCode::Tab),
            b'\r' | b'\n' => Some(KeyCode::Enter),
            0x01..=0x1a => {
                keys.push((
                    KeyCode::Char(char::from(b'a' + b - 1)),
                    KeyModifiers::CONTROL,
                ));
                None
            }
            0x20..=0x7e => Some(KeyCode::Char(char::from(b))),
            _ => None,
        };
        if let Some(code) = key {
            keys.push((code, KeyModifiers::NONE));
        }
    }
    keys
}

/// Apply one key to the TUI state. Returns `true` for an abort key, which
/// the caller turns into [`interrupt_run`] once the state lock is released.
fn handle_key(code: KeyCode, mods: KeyModifiers) -> bool {
    let Ok(mut guard) = state_lock().lock() else {
        return false;
    };
    let Some(st) = guard.as_mut() else {
        return false;
    };
    apply_key(st, code, mods)
}

/// [`handle_key`] on a given state, so tests need not touch the shared one.
fn apply_key(st: &mut State, code: KeyCode, mods: KeyModifiers) -> bool {
    if st.help.open {
        return help_key(st, code, mods);
    }
    match code {
        KeyCode::Char('?') | KeyCode::F(1) => {
            st.help.open = true;
            st.help.scroll = 0;
        }
        KeyCode::Char('l') if mods.contains(KeyModifiers::CONTROL) => {
            REDRAW.store(true, Ordering::Release);
        }
        KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => {
            st.abort_requested = true;
            return true;
        }
        KeyCode::Char('q') | KeyCode::Esc => {
            st.abort_requested = true;
            return true;
        }
        KeyCode::Tab => {
            st.focus_tasks = !st.focus_tasks;
        }
        KeyCode::Char('y') if !mods.contains(KeyModifiers::CONTROL) => copy_selection(st),
        KeyCode::Up | KeyCode::Char('k') => {
            if st.focus_tasks {
                st.selected_task = st.selected_task.saturating_sub(1);
            } else {
                scroll_up(st, 1);
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if st.focus_tasks {
                if st.selected_task + 1 < st.tasks.len() {
                    st.selected_task += 1;
                }
            } else {
                scroll_down(st, 1);
            }
        }
        KeyCode::PageUp => scroll_up(st, PAGE_ROWS),
        KeyCode::Char('b') if mods.contains(KeyModifiers::CONTROL) => scroll_up(st, PAGE_ROWS),
        KeyCode::PageDown => scroll_down(st, PAGE_ROWS),
        KeyCode::Char('f') if mods.contains(KeyModifiers::CONTROL) => scroll_down(st, PAGE_ROWS),
        KeyCode::Home | KeyCode::Char('g') => {
            if st.focus_tasks {
                st.selected_task = 0;
            } else {
                scroll_to_top(st);
            }
        }
        KeyCode::End | KeyCode::Char('G') => {
            if st.focus_tasks {
                st.selected_task = st.tasks.len().saturating_sub(1);
            } else {
                st.follow_tail = true;
                st.scroll = st.logs.len();
                st.scroll_rows = 0;
            }
        }
        KeyCode::Left | KeyCode::Char('h') => {
            // Clamp first, so after the pane grew ← answers at once rather
            // than after the over-shoot is undone.
            let limit = pan_limit(&st.logs, st.out_size.0);
            st.hscroll = st.hscroll.min(limit).saturating_sub(PAN_STEP);
        }
        KeyCode::Right | KeyCode::Char('l') => {
            // Stop where the widest table row's last column reaches the
            // pane's right edge; further would only show blank rows.
            let limit = pan_limit(&st.logs, st.out_size.0);
            st.hscroll = (st.hscroll + PAN_STEP).min(limit);
        }
        _ => {}
    }
    false
}

/// A key while the help panel is open. `Esc` and `q` close it here instead
/// of stopping the run, so closing help can never kill a build; only Ctrl+C
/// still stops the run. Returns `true` for that abort, as [`handle_key`].
fn help_key(st: &mut State, code: KeyCode, mods: KeyModifiers) -> bool {
    let ctrl = mods.contains(KeyModifiers::CONTROL);
    let page = isize::try_from(st.help.height.saturating_sub(1).max(1)).unwrap_or(10);
    match code {
        KeyCode::Char('c') if ctrl => {
            st.abort_requested = true;
            return true;
        }
        KeyCode::Char('l') if ctrl => REDRAW.store(true, Ordering::Release),
        KeyCode::Char('?' | 'q') | KeyCode::Esc | KeyCode::F(1) => st.help.open = false,
        KeyCode::Up | KeyCode::Char('k') => st.help.scroll_by(-1),
        KeyCode::Down | KeyCode::Char('j') => st.help.scroll_by(1),
        KeyCode::PageUp => st.help.scroll_by(-page),
        KeyCode::Char('b') if ctrl => st.help.scroll_by(-page),
        KeyCode::PageDown | KeyCode::Char(' ') => st.help.scroll_by(page),
        KeyCode::Char('f') if ctrl => st.help.scroll_by(page),
        KeyCode::Home | KeyCode::Char('g') => st.help.scroll = 0,
        KeyCode::End | KeyCode::Char('G') => st.help.scroll = st.help.max_scroll(),
        KeyCode::Char(c @ '1'..='4') => {
            st.help.jump(usize::from(c as u8 - b'1'));
        }
        _ => {}
    }
    false
}

/// `y`: copy the selected task (Tasks focus) or the retained log (Output
/// focus) with OSC 52, and say in the log what happened -- the terminal never
/// acknowledges, so a user on one without OSC 52 must be told how to copy
/// by hand (references/clipboard.md rule 2).
fn copy_selection(st: &mut State) {
    let (what, text) = if st.focus_tasks {
        let Some(t) = st.tasks.get(st.selected_task) else {
            return;
        };
        let status = match t.status {
            TaskStatus::Pending => "pending",
            TaskStatus::Running => "running",
            TaskStatus::Done(Outcome::Ok) => "ok",
            TaskStatus::Done(Outcome::Skipped) => "skipped",
            TaskStatus::Done(Outcome::Failed) => "failed",
        };
        let line = match &t.detail {
            Some(d) => format!("{}: {status} ({d})", t.name),
            None => format!("{}: {status}", t.name),
        };
        (format!("task {}", t.name), line)
    } else {
        // Newest lines first into the budget, so an over-long log keeps the
        // end -- the part with the failure in it.
        let mut budget = term::CLIPBOARD_MAX;
        let mut kept: Vec<&str> = Vec::new();
        for l in st.logs.iter().rev() {
            let cost = l.len() + 1;
            if cost > budget {
                break;
            }
            budget -= cost;
            kept.push(l);
        }
        kept.reverse();
        let note = if kept.len() < st.logs.len() {
            format!("the last {} of {} log lines", kept.len(), st.logs.len())
        } else {
            format!("{} log lines", kept.len())
        };
        (note, kept.join("\n"))
    };
    let msg = match term::copy(&text) {
        term::Copied::Sent { bytes } => format!(
            "[INFO] copied {what} ({bytes} bytes) via OSC 52; if the clipboard is empty, this terminal lacks OSC 52 -- Shift+drag selects text by hand"
        ),
        term::Copied::TooLarge { bytes } => {
            format!("[WARN] {what} is {bytes} bytes, over the {} byte OSC 52 limit; not copied", term::CLIPBOARD_MAX)
        }
        term::Copied::Unavailable => {
            "[WARN] clipboard is off (--term-protocols / SPACECRAFT_TERM_PROTOCOLS); not copied".to_owned()
        }
    };
    push_log(st, &msg);
}

/// Fill `area` with the theme's canvas, if the palette paints one. Widgets drawn
/// after it set only foregrounds, so the canvas shows through them.
fn paint_canvas(f: &mut ratatui::Frame<'_>, area: Rect, pal: &Palette) {
    if let Some(bg) = pal.canvas {
        f.render_widget(Block::default().style(Style::default().bg(bg)), area);
    }
}

fn draw_tui(f: &mut ratatui::Frame<'_>, st: &mut State) {
    let pal = Palette::for_out(st.out);
    let area = f.area();
    paint_canvas(f, area, &pal);

    // Output on top (or left), the task list below it (or right), then the
    // key hints, with the overall gauge on the bottom rows -- where the
    // status-bar mode keeps it too.
    let gauge_height = if st.auth_waiting.is_some() { 4 } else { 3 };
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(6),
            Constraint::Length(1),
            Constraint::Length(gauge_height),
        ])
        .split(area);

    // Side-by-side log pane + task list on wide terminals (>= 90 cols), the
    // task list on the right; stacked on narrower terminals, the task list
    // under the output, so both remain legible everywhere.
    let (tasks_area, logs_area) = if root[0].width >= 90 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(40), Constraint::Length(38)])
            .split(root[0]);
        (cols[1], cols[0])
    } else {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(root[0]);
        (rows[1], rows[0])
    };

    // The pane's inner size, inside its border, as draw_logs computes it.
    fit_view(
        st,
        usize::from(logs_area.width.saturating_sub(2)).max(1),
        usize::from(logs_area.height.saturating_sub(2)).max(1),
    );
    draw_tasks(f, tasks_area, st, &pal);
    draw_logs(f, logs_area, st, &pal);
    draw_footer(f, root[1], st, &pal);
    draw_header(f, root[2], st, &pal);
    if st.help.open {
        draw_help(f, area, st, &pal);
    }
}

/// Smallest terminal that gets a framed panel; below it help takes the
/// whole screen.
const HELP_MIN: (u16, u16) = (60, 16);

/// The `?` panel: centred over the TUI (about 80% of it), or the whole
/// screen on a small terminal. The run goes on underneath; the gauge stays
/// visible around a framed panel.
fn draw_help(f: &mut ratatui::Frame<'_>, area: Rect, st: &mut State, pal: &Palette) {
    use crate::help::Kind;

    let rect = if area.width < HELP_MIN.0 || area.height < HELP_MIN.1 {
        area
    } else {
        let w = area.width * 4 / 5;
        let h = area.height * 4 / 5;
        Rect::new(
            area.x + (area.width - w) / 2,
            area.y + (area.height - h) / 2,
            w,
            h,
        )
    };
    let inner_w = usize::from(rect.width.saturating_sub(4)).max(1);
    let inner_h = usize::from(rect.height.saturating_sub(2)).max(1);
    let (rows, starts) = crate::help::layout(&st.help.flags, &st.help.facts, inner_w);
    st.help.rows = rows.len();
    st.help.height = inner_h;
    st.help.starts = starts;
    st.help.scroll = st.help.scroll.min(st.help.max_scroll());

    let lines: Vec<Line<'_>> = rows
        .iter()
        .skip(st.help.scroll)
        .take(inner_h)
        .map(|r| match r.kind {
            Kind::Section => Line::from(Span::styled(
                r.text.clone(),
                Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
            )),
            Kind::Group => Line::from(Span::styled(
                r.text.clone(),
                Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
            )),
            Kind::Name => {
                let split = r
                    .text
                    .char_indices()
                    .scan(0, |w, (i, c)| {
                        let at = (*w, i);
                        *w += c.width().unwrap_or(0);
                        Some(at)
                    })
                    .find(|(w, _)| *w >= r.name_width)
                    .map_or(r.text.len(), |(_, i)| i);
                let (label, desc) = r.text.split_at(split);
                Line::from(vec![
                    Span::styled(label.to_owned(), Style::default().fg(pal.focus)),
                    Span::styled(desc.to_owned(), Style::default().fg(pal.fg)),
                ])
            }
            Kind::Text => Line::from(Span::styled(r.text.clone(), Style::default().fg(pal.fg))),
            Kind::Note => Line::from(Span::styled(
                r.text.clone(),
                Style::default().fg(pal.structure),
            )),
            Kind::Blank => Line::default(),
        })
        .collect();

    let more = if st.help.max_scroll() == 0 {
        String::new()
    } else {
        format!(" {}/{} ", st.help.scroll + 1, st.help.max_scroll() + 1)
    };
    let block = Block::default()
        .title(" Help · ? or Esc to close · 1-4 sections ")
        .title_bottom(Line::from(more).right_aligned())
        .borders(Borders::ALL)
        .border_style(Style::default().fg(pal.focus))
        .padding(ratatui::widgets::Padding::horizontal(1));
    f.render_widget(Clear, rect);
    paint_canvas(f, rect, pal);
    f.render_widget(Paragraph::new(lines).block(block), rect);
}

fn draw_header(f: &mut ratatui::Frame<'_>, area: Rect, st: &State, pal: &Palette) {
    let (done, total, pct) = overall_counts(st);
    let took = progress::elapsed(st.started.elapsed());
    let spin = progress::spinner(st.out.ascii, st.tick);
    let step = st.current_step.unwrap_or("complete");
    let act = st.activity.as_deref().unwrap_or("");

    let title = if let Some(ref auth) = st.auth_waiting {
        format!(" [WARN] {auth} ")
    } else if act.is_empty() {
        format!(
            " {spin} preflight — {} — [{done}/{total}] {step} ({took}) ",
            crate::steps::HOST
        )
    } else {
        format!(" {spin} preflight — [{done}/{total}] {step}: {act} ({took}) ")
    };

    let border_color = if st.auth_waiting.is_some() {
        pal.warning
    } else {
        pal.structure
    };

    let gauge = Gauge::default()
        .block(
            Block::default()
                .title(Span::styled(
                    title,
                    Style::default()
                        .fg(if st.auth_waiting.is_some() {
                            pal.warning
                        } else {
                            pal.fg
                        })
                        .add_modifier(Modifier::BOLD),
                ))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_color)),
        )
        .gauge_style(Style::default().fg(pal.accent))
        .percent(u16::from(pct))
        .label(format!("{pct}% ({done}/{total} steps)"));
    f.render_widget(gauge, area);
}

fn draw_tasks(f: &mut ratatui::Frame<'_>, area: Rect, st: &State, pal: &Palette) {
    let spin = progress::spinner(st.out.ascii, st.tick);
    let items: Vec<ListItem<'_>> = st
        .tasks
        .iter()
        .enumerate()
        .map(|(idx, t)| {
            let (glyph, color) = match t.status {
                TaskStatus::Pending => (if st.out.ascii { "." } else { "·" }, pal.structure),
                TaskStatus::Running => (spin, pal.accent),
                TaskStatus::Done(Outcome::Ok) => {
                    (if st.out.ascii { "[OK]" } else { "✓" }, pal.success)
                }
                TaskStatus::Done(Outcome::Skipped) => {
                    (if st.out.ascii { "[-]" } else { "–" }, pal.structure)
                }
                TaskStatus::Done(Outcome::Failed) => {
                    (if st.out.ascii { "[!]" } else { "✗" }, pal.error)
                }
            };
            let dur = match (t.status, t.elapsed, t.started) {
                (TaskStatus::Done(_), Some(d), _) => format!(" ({})", progress::elapsed(d)),
                (TaskStatus::Running, _, Some(s)) => {
                    format!(" ({})", progress::elapsed(s.elapsed()))
                }
                _ => String::new(),
            };
            let detail = t
                .detail
                .as_deref()
                .map(|d| {
                    let short: String = d.chars().take(24).collect();
                    format!(" — {short}")
                })
                .unwrap_or_default();
            let selected = st.focus_tasks && idx == st.selected_task;
            let style = if selected {
                Style::default().fg(pal.focus).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(pal.fg)
            };
            let line = Line::from(vec![
                Span::styled(
                    format!("{glyph:<4} "),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(t.name, style),
                Span::styled(dur, Style::default().fg(pal.structure)),
                Span::styled(detail, Style::default().fg(color)),
            ]);
            ListItem::new(line)
        })
        .collect();

    let border = if st.focus_tasks {
        pal.focus
    } else {
        pal.structure
    };
    let list = List::new(items).block(
        Block::default()
            .title(" Tasks ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border)),
    );
    f.render_widget(list, area);
}

/// Columns ←/→ pan table rows by.
const PAN_STEP: usize = 8;

/// A row of a box-drawn table (Nushell's `table`, `update-vendored`'s
/// summary): its columns only line up unwrapped, so it is clipped and panned
/// instead of wrapped.
fn is_table_row(line: &str) -> bool {
    line.chars().any(|c| ('\u{2500}'..='\u{257f}').contains(&c))
}

/// Display width of the widest table row in the log.
fn widest_table_row(logs: &VecDeque<String>) -> usize {
    logs.iter()
        .filter(|l| is_table_row(l))
        .map(|l| UnicodeWidthStr::width(l.as_str()))
        .max()
        .unwrap_or(0)
}

/// The farthest table rows can be panned in a pane `width` columns wide:
/// the widest row's last column at the right edge, and 0 when every table
/// fits. A `width` of 0 (no frame drawn yet) allows the full row width.
fn pan_limit(logs: &VecDeque<String>, width: usize) -> usize {
    widest_table_row(logs).saturating_sub(width)
}

/// Screen rows PgUp/PgDn (and Ctrl+B/F) scroll the Output pane by; the
/// same ten the pane moved by when it scrolled in whole log lines.
const PAGE_ROWS: usize = 10;

/// How many screen rows [`screen_rows`] lays `line` out as, without
/// building them; the scroll keys count rows on every press.
fn row_count(line: &str, width: usize) -> usize {
    if is_table_row(line) {
        return 1;
    }
    let width = width.max(1);
    let (mut rows, mut used) = (1, 0);
    for c in line.chars() {
        let w = UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w > width {
            rows += 1;
            used = 0;
        }
        used += w;
    }
    rows
}

/// Whether the Output pane already shows the first row of the log: every
/// row from the top down to the pane's bottom fits in its height.
fn at_top(st: &State) -> bool {
    let (width, height) = (st.out_size.0, st.out_size.1.max(1));
    let budget = height + st.scroll_rows;
    let mut rows = 0;
    for l in st.logs.iter().take(st.scroll.min(st.logs.len())).rev() {
        rows += row_count(l, width);
        if rows > budget {
            return false;
        }
    }
    true
}

/// Move the Output view `n` screen rows toward older output. A line that
/// wraps is walked a row at a time, so its first rows can be reached even
/// when it is taller than the pane. Stops once the log's first row shows.
fn scroll_up(st: &mut State, n: usize) {
    if st.follow_tail {
        st.follow_tail = false;
        st.scroll = st.logs.len();
        st.scroll_rows = 0;
    }
    let width = st.out_size.0;
    for _ in 0..n {
        let end = st.scroll.min(st.logs.len());
        if end == 0 || at_top(st) {
            return;
        }
        if st.scroll_rows + 1 < row_count(&st.logs[end - 1], width) {
            st.scroll_rows += 1;
        } else {
            st.scroll = end - 1;
            st.scroll_rows = 0;
        }
    }
}

/// Move the Output view `n` screen rows toward newer output, following
/// the tail again once its last row is at the bottom.
fn scroll_down(st: &mut State, n: usize) {
    let width = st.out_size.0;
    for _ in 0..n {
        if st.follow_tail {
            return;
        }
        let end = st.scroll.min(st.logs.len());
        if st.scroll_rows > 0 {
            st.scroll_rows -= 1;
        } else if end < st.logs.len() {
            // The next row is the first of line `end`: it becomes the
            // bottom line with all but that row still hidden.
            st.scroll = end + 1;
            st.scroll_rows = row_count(&st.logs[end], width) - 1;
        }
        if st.scroll >= st.logs.len() && st.scroll_rows == 0 {
            st.follow_tail = true;
        }
    }
}

/// Show the log from its first row: the bottom of the pane goes to the
/// row `height` rows down. A log shorter than the pane shows whole.
fn scroll_to_top(st: &mut State) {
    let (width, height) = (st.out_size.0, st.out_size.1.max(1));
    st.follow_tail = false;
    st.scroll = st.logs.len();
    st.scroll_rows = 0;
    let mut rows = 0;
    for (i, l) in st.logs.iter().enumerate() {
        rows += row_count(l, width);
        if rows >= height {
            st.scroll = i + 1;
            st.scroll_rows = rows - height;
            return;
        }
    }
}

/// Record the Output pane's size for the keys, and bring the pan and the
/// row offset back inside what this size and the current log allow: a
/// wider pane needs less pan, and a resize re-wraps the bottom line.
fn fit_view(st: &mut State, width: usize, height: usize) {
    st.out_size = (width, height);
    st.hscroll = st.hscroll.min(pan_limit(&st.logs, width));
    let end = st.scroll.min(st.logs.len());
    st.scroll_rows = match end.checked_sub(1) {
        Some(i) if !st.follow_tail => st.scroll_rows.min(row_count(&st.logs[i], width) - 1),
        _ => 0,
    };
}

/// Lay one log line out as the screen rows it takes in a pane `width`
/// columns wide: a table row is one row, starting `hscroll` columns in and
/// clipped at the edge; any other line wraps at the edge. Wrapping here, not
/// in ratatui, is what lets the pane count rows and keep the newest in view.
fn screen_rows(line: &str, width: usize, hscroll: usize) -> Vec<String> {
    let width = width.max(1);
    if is_table_row(line) {
        let mut row = String::new();
        let (mut col, mut used) = (0, 0);
        for c in line.chars() {
            let w = UnicodeWidthChar::width(c).unwrap_or(0);
            if col >= hscroll {
                if used + w > width {
                    break;
                }
                row.push(c);
                used += w;
            }
            col += w;
        }
        return vec![row];
    }
    let mut rows = vec![String::new()];
    let mut used = 0;
    for c in line.chars() {
        let w = UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w > width {
            rows.push(String::new());
            used = 0;
        }
        if let Some(row) = rows.last_mut() {
            row.push(c);
        }
        used += w;
    }
    rows
}

fn draw_logs(f: &mut ratatui::Frame<'_>, area: Rect, st: &State, pal: &Palette) {
    let inner_height = usize::from(area.height.saturating_sub(2)).max(1);
    let inner_width = usize::from(area.width.saturating_sub(2)).max(1);
    let total = st.logs.len();
    let end = if st.follow_tail {
        total
    } else {
        st.scroll.min(total)
    };

    // Within bounds even before `fit_view` has seen this size.
    let hscroll = st.hscroll.min(pan_limit(&st.logs, inner_width));
    // The bottom line's rows scrolled below the pane are left out.
    let mut skip = if st.follow_tail { 0 } else { st.scroll_rows };

    // Fill the pane upwards from `end` with screen rows, so the newest line
    // is always the bottom one however many rows the lines above it wrap to.
    let mut lines: Vec<Line<'_>> = Vec::with_capacity(inner_height);
    let mut clipped = false;
    for l in st.logs.iter().take(end).rev() {
        if lines.len() >= inner_height {
            break;
        }
        let color = if l.starts_with("[ERROR]") {
            pal.error
        } else if l.starts_with("[WARN]") {
            pal.warning
        } else if l.starts_with("[OK]") {
            pal.success
        } else {
            pal.fg
        };
        if is_table_row(l) && UnicodeWidthStr::width(l.as_str()) > inner_width {
            clipped = true;
        }
        for row in screen_rows(l, inner_width, hscroll).into_iter().rev() {
            if lines.len() >= inner_height {
                break;
            }
            if skip > 0 {
                skip -= 1;
                continue;
            }
            lines.push(Line::from(Span::styled(row, Style::default().fg(color))));
        }
    }
    lines.reverse();

    let border = if st.focus_tasks {
        pal.structure
    } else {
        pal.focus
    };
    let pan = if clipped || hscroll > 0 {
        " [←/→ pan]"
    } else {
        ""
    };
    let title = match st.activity.as_deref() {
        Some(act) if !act.is_empty() => format!(" Output{pan} — {act} "),
        _ => format!(" Output{pan} "),
    };
    let p = Paragraph::new(lines).block(
        Block::default()
            .title(title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border)),
    );
    f.render_widget(p, area);
}

fn draw_footer(f: &mut ratatui::Frame<'_>, area: Rect, st: &State, pal: &Palette) {
    let focus = if st.focus_tasks { "Tasks" } else { "Output" };
    // Longest first; the first that fits is shown, so `Copy: y` and
    // `Abort: q` survive an 80-column terminal instead of being cut off.
    let variants = [
        format!(
            " Help: ? | Focus: {focus} (Tab) | Scroll: ↑/↓ or j/k, PgUp/PgDn or Ctrl+B/F, Home/End or g/G | Pan: ←/→ or h/l | Copy: y | Redraw: Ctrl+L | Abort: q / Esc / Ctrl+C"
        ),
        format!(" Help: ? | Focus: {focus} (Tab) | Scroll: ↑/↓ j/k PgUp/PgDn g/G | Pan: ←/→ | Copy: y | Abort: q / Esc"),
        format!(" ? help | {focus} (Tab) | ↑/↓ scroll | y copy | q abort"),
        " ? help | y copy | q abort".to_owned(),
    ];
    let width = usize::from(area.width);
    let text = variants
        .iter()
        .find(|v| v.chars().count() <= width)
        .unwrap_or(&variants[variants.len() - 1])
        .clone();
    let p = Paragraph::new(Span::styled(text, Style::default().fg(pal.structure)));
    f.render_widget(p, area);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with(tasks: Vec<TaskEntry>, logs: &[&str]) -> State {
        State {
            out: Out::for_tests(true),
            started: Instant::now(),
            tick: 0,
            tasks,
            current_step: None,
            activity: None,
            sub_progress: None,
            auth_waiting: None,
            logs: logs.iter().map(|l| (*l).to_owned()).collect(),
            scroll: 0,
            scroll_rows: 0,
            hscroll: 0,
            out_size: (0, 0),
            follow_tail: true,
            selected_task: 0,
            focus_tasks: true,
            suspended: false,
            abort_requested: false,
            log_file: None,
            help: crate::help::Help::default(),
        }
    }

    fn task(name: &'static str, status: TaskStatus) -> TaskEntry {
        TaskEntry {
            name,
            status,
            detail: None,
            started: None,
            elapsed: Some(Duration::from_secs(61)),
        }
    }

    #[test]
    fn table_rows_are_clipped_and_panned_not_wrapped() {
        let row = "│  0 │ claude-desktop        │ 5.11492.5     │";
        assert!(is_table_row(row));
        assert_eq!(screen_rows(row, 10, 0), vec!["│  0 │ cla".to_owned()]);
        assert_eq!(screen_rows(row, 10, 5), vec!["│ claude-d".to_owned()]);
        assert_eq!(screen_rows(row, 100, 0), vec![row.to_owned()]);
    }

    #[test]
    fn output_pane_keeps_the_newest_line_at_the_bottom() {
        let long = "x".repeat(200);
        let st = state_with(
            Vec::new(),
            &[
                long.as_str(),
                "╭────┬───────────────────────┬───────────────╮",
                "│  0 │ claude-desktop        │ 5.11492.5     │",
                "[OK] update-vendored: ok",
            ],
        );
        let mut term = Terminal::new(ratatui::backend::TestBackend::new(30, 8)).unwrap();
        term.draw(|f| draw_logs(f, f.area(), &st, &Palette::for_out(st.out)))
            .unwrap();
        let buf = term.backend().buffer();
        let row = |y: u16| -> String { (1..29).map(|x| buf[(x, y)].symbol().to_owned()).collect() };
        assert!(row(6).starts_with("[OK] update-vendored: ok"));
        assert!(row(5).starts_with("│  0 │ claude-desktop"));
        assert!(row(4).starts_with("╭────┬"));
        assert!(row(1).chars().all(|c| c == 'x'));
    }

    fn state_with_help() -> State {
        let mut st = state_with(vec![task("sync", TaskStatus::Running)], &["line"]);
        st.help = crate::help::Help::new(
            crate::help::flags(&crate::cli_command()),
            crate::help::RunFacts::from_process(None, false),
        );
        st
    }

    /// The whole screen as text, one string per row.
    fn screen(st: &mut State, w: u16, h: u16) -> Vec<String> {
        let mut term = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        term.draw(|f| draw_tui(f, st)).unwrap();
        let buf = term.backend().buffer();
        (0..h)
            .map(|y| (0..w).map(|x| buf[(x, y)].symbol().to_owned()).collect())
            .collect()
    }

    #[test]
    fn question_mark_opens_help_and_esc_closes_it_without_stopping() {
        let mut st = state_with_help();
        assert!(!apply_key(&mut st, KeyCode::Char('?'), KeyModifiers::NONE));
        assert!(st.help.open);
        for close in [
            KeyCode::Esc,
            KeyCode::Char('q'),
            KeyCode::Char('?'),
            KeyCode::F(1),
        ] {
            st.help.open = true;
            assert!(
                !apply_key(&mut st, close, KeyModifiers::NONE),
                "{close:?} aborted"
            );
            assert!(!st.help.open, "{close:?} left help open");
            assert!(!st.abort_requested, "{close:?} stopped the run");
        }
        // Outside help, Esc still stops the run.
        assert!(apply_key(&mut st, KeyCode::Esc, KeyModifiers::NONE));
    }

    #[test]
    fn ctrl_c_stops_the_run_even_from_help() {
        let mut st = state_with_help();
        st.help.open = true;
        assert!(apply_key(
            &mut st,
            KeyCode::Char('c'),
            KeyModifiers::CONTROL
        ));
        assert!(st.abort_requested);
    }

    #[test]
    fn help_draws_framed_at_80x24_and_full_screen_at_40x12() {
        let mut st = state_with_help();
        st.help.open = true;
        let big = screen(&mut st, 80, 24);
        assert!(
            big.iter().any(|r| r.contains("Help · ? or Esc to close")),
            "{big:#?}"
        );
        assert!(big.iter().any(|r| r.contains("1  Keys")), "{big:#?}");
        // Framed: the progress bar still shows below the panel.
        assert!(
            big[23].contains("steps") || big[22].contains("steps"),
            "{big:#?}"
        );

        let small = screen(&mut st, 40, 12);
        assert!(small[0].contains("Help"), "{small:#?}");
        assert!(st.help.max_scroll() > 0, "a 40x12 panel must scroll");
        // Section 3 jumps to All flags.
        apply_key(&mut st, KeyCode::Char('3'), KeyModifiers::NONE);
        let flags = screen(&mut st, 40, 12);
        assert!(
            flags.iter().any(|r| r.contains("3  All flags")),
            "{flags:#?}"
        );
    }

    /// The rows the Output pane shows for `st`, drawn `w` x `h` inside its
    /// border, after `fit_view` has seen that size.
    fn pane_rows(st: &mut State, w: u16, h: u16) -> Vec<String> {
        fit_view(st, usize::from(w), usize::from(h));
        let mut term = Terminal::new(ratatui::backend::TestBackend::new(w + 2, h + 2)).unwrap();
        term.draw(|f| draw_logs(f, f.area(), st, &Palette::for_out(st.out)))
            .unwrap();
        let buf = term.backend().buffer();
        (1..=h)
            .map(|y| (1..=w).map(|x| buf[(x, y)].symbol().to_owned()).collect())
            .collect()
    }

    #[test]
    fn row_count_matches_the_laid_out_rows() {
        for line in [
            "",
            "abc",
            "abcdefghij",
            "│ table │ row │ wider than │ pane │",
            "日本語のテキスト",
        ] {
            for width in [1, 3, 4, 10, 80] {
                assert_eq!(
                    row_count(line, width),
                    screen_rows(line, width, 0).len(),
                    "{line:?} at {width}"
                );
            }
        }
    }

    #[test]
    fn a_line_taller_than_the_pane_scrolls_to_its_first_row() {
        // One 12-row line in a 4-row pane, with a line after it.
        let tall: String = ('a'..='l').map(|c| c.to_string().repeat(4)).collect();
        let mut st = state_with(Vec::new(), &[tall.as_str(), "next"]);
        st.focus_tasks = false;
        assert_eq!(pane_rows(&mut st, 4, 4), ["jjjj", "kkkk", "llll", "next"]);

        scroll_up(&mut st, 1);
        assert_eq!(pane_rows(&mut st, 4, 4), ["iiii", "jjjj", "kkkk", "llll"]);
        scroll_up(&mut st, 8);
        assert_eq!(pane_rows(&mut st, 4, 4), ["aaaa", "bbbb", "cccc", "dddd"]);
        // At the first row the view stops rather than scrolling into blanks.
        scroll_up(&mut st, 5);
        assert_eq!(pane_rows(&mut st, 4, 4), ["aaaa", "bbbb", "cccc", "dddd"]);

        // Back down a row at a time, and onto the tail again.
        scroll_down(&mut st, 1);
        assert_eq!(pane_rows(&mut st, 4, 4), ["bbbb", "cccc", "dddd", "eeee"]);
        scroll_down(&mut st, 100);
        assert!(st.follow_tail);
        assert_eq!(pane_rows(&mut st, 4, 4), ["jjjj", "kkkk", "llll", "next"]);
    }

    #[test]
    fn home_shows_the_first_rows_and_new_lines_do_not_move_the_view() {
        let lines: Vec<String> = (0..10).map(|i| format!("line {i}")).collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let mut st = state_with(Vec::new(), &refs);
        st.focus_tasks = false;
        pane_rows(&mut st, 10, 3);
        scroll_to_top(&mut st);
        assert_eq!(
            pane_rows(&mut st, 10, 3),
            ["line 0    ", "line 1    ", "line 2    "]
        );
        push_log(&mut st, "line 10");
        assert_eq!(
            pane_rows(&mut st, 10, 3),
            ["line 0    ", "line 1    ", "line 2    "]
        );
    }

    #[test]
    fn panning_stops_with_the_widest_row_at_the_right_edge() {
        let row = "│abcdefghijklmno";
        let mut st = state_with(Vec::new(), &[row]);
        st.focus_tasks = false;
        pane_rows(&mut st, 10, 1);
        // 16 columns in a 10-column pane: at most 6 to pan.
        st.hscroll = 16;
        assert_eq!(pane_rows(&mut st, 10, 1), ["fghijklmno"]);
        assert_eq!(st.hscroll, 6);
        // A pane the table fits in pans not at all.
        assert_eq!(pane_rows(&mut st, 20, 1), [format!("{row}    ")]);
        assert_eq!(st.hscroll, 0);
    }

    #[test]
    fn plain_lines_wrap_at_the_pane_edge() {
        assert_eq!(
            screen_rows("abcdefghij", 4, 8),
            vec!["abcd".to_owned(), "efgh".to_owned(), "ij".to_owned()]
        );
        assert_eq!(screen_rows("", 4, 0), vec![String::new()]);
        assert!(!is_table_row("[OK] built .#ollama"));
    }

    #[test]
    fn inserting_a_task_keeps_the_selection_on_its_task() {
        let mut st = state_with(
            vec![
                task("sync", TaskStatus::Done(Outcome::Ok)),
                task("gc", TaskStatus::Pending),
                task("rebuild", TaskStatus::Pending),
            ],
            &[],
        );
        st.selected_task = 1;
        insert_task(&mut st, 1, task("token", TaskStatus::Done(Outcome::Ok)));
        assert_eq!(st.tasks[st.selected_task].name, "gc");
        insert_task(&mut st, 4, task("tail", TaskStatus::Pending));
        assert_eq!(st.tasks[st.selected_task].name, "gc");
        insert_task(&mut st, 0, task("head", TaskStatus::Pending));
        assert_eq!(st.tasks[st.selected_task].name, "gc");
    }

    #[test]
    fn exit_summary_lists_tasks_without_log_on_success() {
        let st = state_with(
            vec![
                task("sync", TaskStatus::Done(Outcome::Ok)),
                task("gc", TaskStatus::Done(Outcome::Skipped)),
            ],
            &["building foo"],
        );
        let text = exit_summary(&st);
        assert!(text.starts_with("preflight: 2/2 steps in "));
        assert!(text.contains("[OK]   sync (1m01s)"));
        assert!(text.contains("[SKIP] gc"));
        assert!(!text.contains("building foo"));
    }

    fn segments(input: &[u8]) -> Vec<(String, bool)> {
        let mut reader = std::io::Cursor::new(input.to_vec());
        let mut buf = Vec::new();
        let mut out = Vec::new();
        while let Some(redraw) = next_segment(&mut reader, &mut buf) {
            out.push((strip_osc_and_csi(&String::from_utf8_lossy(&buf)), redraw));
        }
        out
    }

    #[test]
    fn cursor_moves_end_a_redraw_frame_like_cr() {
        // Clack's spinner: back to column 1, erase down, next frame.
        let got = segments(b"\x1b[999D\x1b[JUpgrading.\x1b[999D\x1b[JUpgrading..\x1b[999D\x1b[J\xe2\x97\x87 Upgraded\n");
        let logged: Vec<_> = got
            .iter()
            .filter(|(t, r)| !r && !t.trim().is_empty())
            .collect();
        assert_eq!(logged.len(), 1);
        assert_eq!(logged[0].0, "\u{25c7} Upgraded");
        assert!(got.iter().any(|(t, r)| *r && t == "Upgrading."));
    }

    #[test]
    fn erase_and_colour_codes_do_not_split_a_line() {
        let got = segments(b"\x1b[32mok\x1b[0m done\x1b[K\nnext\n");
        assert_eq!(
            got,
            vec![("ok done".to_owned(), false), ("next".to_owned(), false)]
        );
    }

    #[test]
    fn forward_cursor_moves_are_padding_not_redraws() {
        // Column 20, and position row 1 column 20: both move forward.
        assert_eq!(
            segments(b"package\x1b[20Gfailed\n"),
            vec![("package failed".to_owned(), false)]
        );
        assert_eq!(
            segments(b"package\x1b[1;20Hfailed\n"),
            vec![("package failed".to_owned(), false)]
        );
        // Back two columns of seven is an edit, not a redraw of the line.
        assert_eq!(
            segments(b"package\x1b[2Dxx\n"),
            vec![("package xx".to_owned(), false)]
        );
        // Column 1 and an up move are redraws.
        assert_eq!(segments(b"a\x1b[Gb\n")[0], ("a".to_owned(), true));
        assert_eq!(segments(b"a\x1b[1Ab\n")[0], ("a".to_owned(), true));
    }

    #[test]
    fn carriage_return_and_trailing_text_still_work() {
        let got = segments(b"50%\r100%\rdone");
        assert_eq!(
            got,
            vec![
                ("50%".to_owned(), true),
                ("100%".to_owned(), true),
                ("done".to_owned(), false)
            ]
        );
    }

    #[test]
    fn exit_summary_names_the_full_log() {
        let path = std::env::temp_dir().join(format!("preflight-test-{}.log", std::process::id()));
        let file = File::create(&path).expect("temp dir is writable");
        let mut st = state_with(vec![task("sync", TaskStatus::Done(Outcome::Ok))], &[]);
        st.log_file = Some((path.clone(), file));
        push_log(&mut st, "\x1b[38;5;154m[OK]\x1b[0m built");
        let text = exit_summary(&st);
        assert!(text.ends_with(&format!("full log: {}\n", path.display())));
        let logged = std::fs::read_to_string(&path).expect("log was written");
        let _ = std::fs::remove_file(&path);
        assert_eq!(logged, "[OK] built\n");
    }

    #[test]
    fn exit_summary_replays_log_tail_on_failure() {
        let lines: Vec<String> = (0..50).map(|i| format!("line {i}")).collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let st = state_with(
            vec![
                task("switch", TaskStatus::Done(Outcome::Failed)),
                task("mirror", TaskStatus::Pending),
            ],
            &refs,
        );
        let text = exit_summary(&st);
        assert!(text.contains("[FAIL] switch"));
        assert!(text.contains("[----] mirror"));
        assert!(text.contains("last 40 log lines:"));
        assert!(text.contains("  line 49"));
        assert!(!text.contains("line 9\n"));
        assert!(!text.contains("full log:"));
    }

    #[test]
    fn legacy_keys_decode_typeahead() {
        let k = legacy_keys(
            b"q\x1b[A\x1b[6~\x03\x1b\t\x1b[1;5C\x1b[1~\x1b[4~\x1bOq\x1bOy\x1bj\x1b\x1bO",
        );
        assert_eq!(
            k,
            vec![
                (KeyCode::Char('q'), KeyModifiers::NONE),
                (KeyCode::Up, KeyModifiers::NONE),
                (KeyCode::PageDown, KeyModifiers::NONE),
                (KeyCode::Char('c'), KeyModifiers::CONTROL),
                (KeyCode::Esc, KeyModifiers::NONE),
                (KeyCode::Tab, KeyModifiers::NONE),
                (KeyCode::Home, KeyModifiers::NONE),
                (KeyCode::End, KeyModifiers::NONE),
                (KeyCode::Char('j'), KeyModifiers::ALT),
                (KeyCode::Esc, KeyModifiers::NONE),
            ]
        );
    }

    #[test]
    fn fraction_percent_extracts_nix_and_vendored_counters() {
        assert_eq!(
            extract_fraction_percent("[3/12] building .#ollama …"),
            Some(25)
        );
        assert_eq!(
            extract_fraction_percent("  [12/12] checking artcraft"),
            Some(100)
        );
        assert_eq!(extract_fraction_percent("plain line without counter"), None);
    }

    #[test]
    fn strip_sequences_removes_csi_and_osc() {
        let s = "\x1b[38;5;154m[OK]\x1b[0m \x1b]2;title\x07done\r";
        assert_eq!(strip_osc_and_csi(s), "[OK] done");
    }
}
