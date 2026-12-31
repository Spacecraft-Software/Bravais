// SPDX-License-Identifier: GPL-3.0-or-later
//
// Modern terminal protocols for the slider (the spacecraft-tui-protocols
// skill). The slider reads keys, shows no image, copies nothing, runs nothing
// long and has no mouse regions, so the kitty keyboard protocol is the one
// protocol it speaks.
//
// The skill's five rules, as they land here:
//
// 1. Gate: nothing is probed or sent for an agent or CI, or when `TERM` is
//    unset, `dumb` or `linux` (the kernel console). The slider itself already
//    requires a terminal on stdin and stdout.
// 2. Probe once: crossterm's `supports_keyboard_enhancement` writes `CSI ? u`
//    fenced by DA1 and keeps keys typed meanwhile for the event loop. It waits
//    up to 2 s, a time only a terminal that ignores DA1 ever costs.
// 3. Restore: the flags are popped before the alternate screen is left, on the
//    normal exit, on an error, on a panic and on SIGHUP, SIGINT, SIGQUIT and
//    SIGTERM.
// 4. No collisions: the flags are pushed only after a positive probe, or when
//    the user forces the protocol on.
// 5. Override: `--term-protocols` over `SPACECRAFT_TERM_PROTOCOLS`.
//
// Rust guideline compliant 2026-05-18

use std::io::{self, stdout};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use ratatui::crossterm::cursor::Show;
use ratatui::crossterm::event::{
    KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::supports_keyboard_enhancement;
use ratatui::DefaultTerminal;
use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};

/// The override list's variable (skill §2.5).
pub const ENV: &str = "SPACECRAFT_TERM_PROTOCOLS";

/// Every name a list accepts. Those the slider has no use for are accepted
/// too, so one variable can serve every Spacecraft program.
pub const NAMES: [&str; 7] = [
    "keyboard",
    "graphics",
    "animation",
    "clipboard",
    "clipboard-rich",
    "progress",
    "pointer",
];

/// What an override list says about the protocol the slider speaks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Request {
    /// Forced on or off; `None` leaves it to the probe.
    pub keyboard: Option<bool>,
}

impl Request {
    /// Parse `+name,-name,name,all`. A bare name means `+name`, later items
    /// win, and empty items are ignored.
    ///
    /// # Errors
    ///
    /// Returns a message naming the first item that is not a protocol.
    pub fn parse(list: &str) -> Result<Self, String> {
        let mut request = Self::default();
        for item in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (on, name) = match item.strip_prefix('-') {
                Some(name) => (false, name),
                None => (true, item.strip_prefix('+').unwrap_or(item)),
            };
            if name == "all" || name == "keyboard" {
                request.keyboard = Some(on);
            } else if !NAMES.contains(&name) {
                return Err(format!("unknown terminal protocol {item:?}"));
            }
        }
        Ok(request)
    }

    /// This request (the flag) laid over `lower` (the variable).
    #[must_use]
    pub fn over(self, lower: Self) -> Self {
        Self {
            keyboard: self.keyboard.or(lower.keyboard),
        }
    }
}

/// Whether the keyboard protocol is in use, and why, for `--verbose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub enabled: bool,
    pub reason: &'static str,
}

/// Why nothing may be probed or sent here, if so (skill §2.1).
pub fn gate(agent: bool, term: Option<&str>) -> Option<&'static str> {
    if agent {
        return Some("agent or CI environment");
    }
    match term {
        None | Some("") => Some("TERM is unset"),
        Some("dumb") => Some("TERM=dumb"),
        // The kernel console does not speak the protocol.
        Some("linux") => Some("TERM=linux"),
        Some(_) => None,
    }
}

/// The gate beats the override, and the override beats the probe. `probe` runs
/// only when neither has decided.
pub fn keyboard(
    closed: Option<&'static str>,
    forced: Option<bool>,
    probe: impl FnOnce() -> bool,
) -> State {
    let (enabled, reason) = match (closed, forced) {
        (Some(why), _) => (false, why),
        (None, Some(true)) => (true, "forced on"),
        (None, Some(false)) => (false, "forced off"),
        (None, None) if probe() => (true, "the terminal answered CSI ? u"),
        (None, None) => (false, "no reply to CSI ? u; legacy keys"),
    };
    State { enabled, reason }
}

/// Ask the terminal whether it speaks the protocol. A failed probe is "no".
pub fn probe() -> bool {
    supports_keyboard_enhancement().unwrap_or(false)
}

/// The full screen is up and must be taken down.
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The keyboard flags are pushed and must be popped.
static PUSHED: AtomicBool = AtomicBool::new(false);
/// Held while a frame is drawn, so a signal restores between frames.
static SCREEN: Mutex<()> = Mutex::new(());

/// The drawing lock. A panic mid-frame poisons it; the screen still needs
/// restoring, so the poison is ignored.
pub fn screen() -> MutexGuard<'static, ()> {
    SCREEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Raw mode and the alternate screen, with every way out covered.
pub fn enter() -> io::Result<DefaultTerminal> {
    watch_signals()?;
    let _screen = screen();
    // `try_init` can fail with raw mode already on and does not undo it.
    let terminal = ratatui::try_init().inspect_err(|_| ratatui::restore())?;
    ACTIVE.store(true, Ordering::Release);
    // Set after `try_init`, so it runs before ratatui's hook leaves the
    // alternate screen: that screen keeps its own stack of keyboard flags.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        pop_keyboard();
        previous(info);
    }));
    Ok(terminal)
}

/// Push flag 1 (disambiguate): `Esc` can no longer be mistaken for the start
/// of another key's sequence.
pub fn push_keyboard() -> io::Result<()> {
    let _screen = screen();
    PUSHED.store(true, Ordering::Release);
    execute!(
        stdout(),
        PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
    )
}

fn pop_keyboard() {
    if PUSHED.swap(false, Ordering::AcqRel) {
        let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
    }
}

/// Undo what was turned on, in reverse order. Safe to call twice.
pub fn restore() {
    if ACTIVE.swap(false, Ordering::AcqRel) {
        pop_keyboard();
        // A signal ends the process without dropping the terminal, which is
        // what would otherwise show the cursor again.
        let _ = execute!(stdout(), Show);
        ratatui::restore();
    }
}

/// On a terminating signal, restore and then die of that same signal, so the
/// exit status is what it would have been.
fn watch_signals() -> io::Result<()> {
    let mut signals = signal_hook::iterator::Signals::new([SIGHUP, SIGINT, SIGQUIT, SIGTERM])?;
    std::thread::Builder::new()
        .name("signals".into())
        .spawn(move || {
            if let Some(signal) = signals.forever().next() {
                // Wait out the frame being drawn and keep the lock to the end.
                let _screen = screen();
                restore();
                let _ = signal_hook::low_level::emulate_default_handler(signal);
                std::process::exit(128 + signal);
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_parse_layer_and_reject() {
        let forced = |list| Request::parse(list).map(|r| r.keyboard);
        assert_eq!(forced("keyboard"), Ok(Some(true)));
        assert_eq!(forced("+keyboard,-keyboard"), Ok(Some(false)));
        assert_eq!(forced("-all"), Ok(Some(false)));
        assert_eq!(forced("+progress, -graphics,"), Ok(None));
        assert_eq!(forced(""), Ok(None));
        assert!(forced("+images").is_err());

        let off = Request::parse("-all").expect("list");
        let on = Request::parse("+keyboard").expect("list");
        assert_eq!(on.over(off).keyboard, Some(true));
        assert_eq!(Request::default().over(off).keyboard, Some(false));
    }

    #[test]
    fn the_gate_beats_the_override_and_neither_probes() {
        let unasked = || -> bool { panic!("probed") };
        assert!(!keyboard(gate(true, Some("wezterm")), Some(true), unasked).enabled);
        for term in [None, Some(""), Some("dumb"), Some("linux")] {
            assert!(!keyboard(gate(false, term), Some(true), unasked).enabled);
        }
        let open = gate(false, Some("xterm-256color"));
        assert!(keyboard(open, Some(true), unasked).enabled);
        assert!(!keyboard(open, Some(false), unasked).enabled);
        assert!(keyboard(open, None, || true).enabled);
        assert!(!keyboard(open, None, || false).enabled);
    }
}
