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
// is a pipe this process owns. One byte written there and echoed back by `cat`
// confirms the lock, since `systemd-inhibit` starts `cat` only after logind
// has granted it. Releasing the lock closes the pipe; so does
// the kernel when `preflight` dies in any way, SIGKILL included, so the
// lock can never outlive the run.
//
// Rust guideline compliant 2026-05-18

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use crate::output::{Level, Out};

/// What logind blocks while the lock is held; see the module comment.
const WHAT: &str = "sleep:handle-lid-switch";

/// Who holds the lock, as `systemd-inhibit --list` and the desktops show it.
const WHO: &str = "Preflight";

/// Why, as `systemd-inhibit --list` and the desktops show it.
const WHY: &str = "Rebuilding the system";

/// How long to wait for the lock to be confirmed. `systemd-inhibit` takes the
/// lock before it starts `cat`, and a refusal (polkit, no logind) makes it exit
/// at once; on this laptop the echo comes back in milliseconds. A lock still
/// unconfirmed after this is reported, and the child is kept in case logind
/// grants it late.
const CONFIRM: Duration = Duration::from_secs(2);

/// A held inhibitor lock. Dropping it releases the lock.
#[derive(Debug)]
pub struct SleepLock {
    child: Option<Child>,
    /// Whether `cat` echoed the byte back, i.e. logind granted the lock. An
    /// unconfirmed `systemd-inhibit` may still be waiting on logind, and EOF on
    /// its input does not end that wait, so dropping it kills it instead.
    confirmed: bool,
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
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(e) => {
                warn(out, &format!("systemd-inhibit did not start: {e}"));
                return Self::nothing();
            }
        };
        // `cat` exists only once the lock is held, so a byte it echoes back
        // confirms the lock; EOF instead means `systemd-inhibit` gave up.
        let echoed = child
            .stdin
            .as_mut()
            .map(|i| i.write_all(b"\n").and_then(|()| i.flush()));
        if let Some(Err(e)) = echoed {
            warn(out, &format!("systemd-inhibit did not take input: {e}"));
        }
        let (tx, rx) = mpsc::channel();
        if let Some(mut stdout) = child.stdout.take() {
            std::thread::spawn(move || {
                let mut byte = [0_u8; 1];
                let _ = tx.send(matches!(stdout.read(&mut byte), Ok(1)));
            });
        }
        let confirmed = match rx.recv_timeout(CONFIRM) {
            Ok(true) => true,
            Ok(false) | Err(RecvTimeoutError::Disconnected) => {
                // EOF: it is exiting, or about to; kill so the wait is bounded.
                let _ = child.kill();
                let status = child
                    .wait()
                    .map_or_else(|e| e.to_string(), |s| s.to_string());
                warn(out, &format!("systemd-inhibit exited ({status})"));
                return Self::nothing();
            }
            Err(RecvTimeoutError::Timeout) => {
                warn(out, "logind has not confirmed the lock");
                false
            }
        };
        Self {
            child: Some(child),
            confirmed,
        }
    }

    /// A value that holds no lock, for when it could not be taken.
    const fn nothing() -> Self {
        Self {
            child: None,
            confirmed: false,
        }
    }
}

impl Drop for SleepLock {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            // EOF on its input ends `cat`, and `systemd-inhibit` releases the
            // lock as its command exits.
            drop(child.stdin.take());
            if !self.confirmed {
                let _ = child.kill();
            }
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
