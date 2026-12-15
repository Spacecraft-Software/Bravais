// SPDX-License-Identifier: GPL-3.0-or-later
//
// Keeps the laptop awake while a rebuild runs.
//
// A suspend in the middle of a run freezes it and leaves it alone, but
// downloads in flight break on the dropped network, the build scratch's USB
// drive can drop off on resume (constraint #59), and a sleep that falls
// inside `nixos-rebuild switch` leaves activation half-done until the lid
// opens again. So from authentication until the switch and its postflight
// are over, `preflight` holds a logind inhibitor lock in `block` mode.
//
// The lock covers two things:
//
// - `sleep`: suspend and hibernate requests from anyone -- a desktop's idle
//   timer, a suspend key, `systemctl suspend` -- are refused while it is
//   held. GNOME's and Plasma's own lid handling ends in such a request too.
// - `handle-lid-switch`: logind's own lid handling (Niri, Margo, LeftWM)
//   ignores sleep locks, because `LidSwitchIgnoreInhibited` defaults to yes.
//   This lock stops it from acting on the lid at all, and logind re-checks the
//   lid while it stays shut (`button_recheck` in `logind-button.c`), so a lid
//   closed during the run suspends the machine once the lock is released.
//
// `idle` is left out on purpose: it would also stop the screen from locking
// while the user is away from a long build.
//
// The lock is held by a `systemd-inhibit ... cat` child whose standard input
// is a pipe this process owns. Releasing the lock closes the pipe; so does
// the kernel when `preflight` dies in any way, SIGKILL included, so the
// lock can never outlive the run.
//
// Rust guideline compliant 2026-05-18

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::output::{Level, Out};

/// What logind blocks while the lock is held; see the module comment.
const WHAT: &str = "sleep:handle-lid-switch";

/// Who holds the lock, as `systemd-inhibit --list` and the desktops show it.
const WHO: &str = "Preflight";

/// Why, as `systemd-inhibit --list` and the desktops show it.
const WHY: &str = "Rebuilding the system";

/// How long to watch the child after spawning it. A refused lock (polkit, no
/// logind) makes `systemd-inhibit` exit at once; once it has started `cat`, it
/// stays put. Short enough not to be felt at the start of a rebuild.
const SETTLE: Duration = Duration::from_millis(300);

/// How often to look at the child while it settles.
const SETTLE_POLL: Duration = Duration::from_millis(20);

/// A held inhibitor lock. Dropping it releases the lock.
#[derive(Debug)]
pub struct SleepLock {
    child: Option<Child>,
}

impl SleepLock {
    /// Takes the lock. A rebuild is never refused for want of it: when the lock
    /// cannot be taken, this warns and returns a value that holds nothing.
    pub fn hold(out: Out) -> Self {
        let spawned = Command::new("systemd-inhibit")
            .args([
                &format!("--what={WHAT}"),
                &format!("--who={WHO}"),
                &format!("--why={WHY}"),
                "--mode=block",
                "cat",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(e) => {
                warn(out, &format!("systemd-inhibit did not start: {e}"));
                return Self { child: None };
            }
        };
        let started = Instant::now();
        while started.elapsed() < SETTLE {
            match child.try_wait() {
                Ok(None) => std::thread::sleep(SETTLE_POLL),
                Ok(Some(status)) => {
                    warn(out, &format!("systemd-inhibit exited ({status})"));
                    return Self { child: None };
                }
                Err(e) => {
                    warn(out, &format!("systemd-inhibit could not be checked: {e}"));
                    break;
                }
            }
        }
        Self { child: Some(child) }
    }
}

impl Drop for SleepLock {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            // EOF on its input ends `cat`, and `systemd-inhibit` releases the
            // lock as its command exits.
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }
}

fn warn(out: Out, why: &str) {
    out.say(
        Level::Warn,
        &format!(
            "cannot hold off suspend during the rebuild: {why}; avoid suspending until it ends"
        ),
    );
}
