// SPDX-License-Identifier: GPL-3.0-or-later
// Rust guideline compliant 2026-05-18

//! Runs the `steelbore-screensaver` script and remembers whether it showed.
//!
//! A start can be skipped (screen locked, idle inhibited), and the matching
//! resume must then not run `stop`: tracking `shown` keeps the log honest
//! and avoids a pointless process per resume.

use std::path::PathBuf;
use std::process::Command;

/// The screensaver script and whether this daemon last started it.
#[derive(Debug)]
pub struct Saver {
    /// Path to `steelbore-screensaver`.
    path: PathBuf,
    /// Whether `start` ran since the last `stop`.
    shown: std::cell::Cell<bool>,
}

impl Saver {
    /// Wraps the script at `path`.
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            shown: std::cell::Cell::new(false),
        }
    }

    /// The session went idle: start the saver unless the session says not to.
    pub fn idle(&self, bus: Option<&zbus::blocking::Connection>) {
        if let Some(reason) = bus.and_then(crate::session::blocked) {
            eprintln!("idle: screensaver skipped ({reason})");
            return;
        }
        eprintln!("idle: starting screensaver");
        self.run("start");
        self.shown.set(true);
    }

    /// The user is back: stop the saver if this daemon started it.
    pub fn resumed(&self) {
        if self.shown.replace(false) {
            eprintln!("active: stopping screensaver");
            self.run("stop");
        }
    }

    /// Runs `<script> <verb>`, logging a failure without giving up: one
    /// failed start must not end the daemon for the rest of the session.
    fn run(&self, verb: &str) {
        match Command::new(&self.path).arg(verb).status() {
            Ok(status) if status.success() => {}
            Ok(status) => eprintln!("{} {verb}: exited with {status}", self.path.display()),
            Err(error) => eprintln!("{} {verb}: {error}", self.path.display()),
        }
    }
}
