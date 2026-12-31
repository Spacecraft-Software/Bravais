// SPDX-License-Identifier: GPL-3.0-or-later
//
// The graphical slider is an eww window named `brightness`, drawn by the same
// daemon as the bar (users/mj/eww.nix, modules/desktops/leftwm.nix), so it
// takes the bar's theme and needs no toolkit of its own. This module finds
// that daemon and asks it to show or hide the window.
//
// Rust guideline compliant 2026-05-18

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// eww from Nix when packaged (a store path), the bare name otherwise.
const EWW: &str = match option_env!("STEELBORE_EWW") {
    Some(p) => p,
    None => "eww",
};

/// The window both eww configs define.
const WINDOW: &str = "brightness";

/// What to do with the slider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Action {
    /// Open it, or close it when it is open
    Toggle,
    /// Open it
    Open,
    /// Close it
    Close,
}

impl Action {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Open => "open",
            Self::Close => "close",
        }
    }

    fn args(self) -> &'static [&'static str] {
        match self {
            Self::Toggle => &["open", "--toggle", WINDOW],
            Self::Open => &["open", WINDOW],
            Self::Close => &["close", WINDOW],
        }
    }
}

/// The two config directories Bravais ships: `eww` (Niri, Margo) and
/// `eww-leftwm`. An X11-only session tries the `LeftWM` one first.
fn candidates(config_home: &std::path::Path, x11_only: bool) -> [PathBuf; 2] {
    let wayland = config_home.join("eww");
    let x11 = config_home.join("eww-leftwm");
    if x11_only {
        [x11, wayland]
    } else {
        [wayland, x11]
    }
}

fn eww(config: &std::path::Path) -> Command {
    let mut cmd = Command::new(EWW);
    cmd.arg("--config")
        .arg(config)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

/// The config directory whose daemon answers, if any.
pub fn running_config(forced: Option<PathBuf>) -> Option<PathBuf> {
    // A directory given with `--config` needs no home to be found.
    let dirs = if let Some(dir) = forced {
        vec![dir]
    } else {
        let home = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        let x11_only =
            std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_some();
        candidates(&home, x11_only).to_vec()
    };
    dirs.into_iter()
        .find(|dir| dir.is_dir() && eww(dir).arg("ping").status().is_ok_and(|s| s.success()))
}

/// Show or hide the slider through the daemon at `config`.
pub fn run(config: &std::path::Path, action: Action) -> Result<(), String> {
    match eww(config).args(action.args()).status() {
        // Closing a window that is not open is already the wanted state.
        Ok(s) if s.success() || action == Action::Close => Ok(()),
        Ok(s) => Err(format!("eww exited with {s}")),
        Err(e) => Err(format!("cannot run eww: {e}")),
    }
}
