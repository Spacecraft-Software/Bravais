// SPDX-License-Identifier: GPL-3.0-or-later
//
// Show an image in the running session now. Which mechanism depends on the
// session, not on a flag: awww on a wlroots-style Wayland compositor (Niri,
// Margo), the X11 root window under LeftWM, and the desktop's own setting
// under GNOME, Plasma or COSMIC.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use serde::Serialize;

use crate::desktops::{self, Desktop};

/// How long to wait for awww-daemon at login. The compositor starts the
/// daemon and Cyclorama side by side, and the daemon needs a moment to bind its
/// socket; five seconds is far beyond what it takes on a cold boot.
const DAEMON_WAIT: Duration = Duration::from_secs(5);
const DAEMON_POLL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Session {
    /// awww (or its predecessor swww) on a Wayland compositor.
    Awww,
    /// The X11 root window.
    X11Root,
    /// GNOME, Plasma or COSMIC: the desktop draws its own wallpaper.
    Desktop(Desktop),
}

/// The session this process runs in, from the environment the session
/// manager exports. `None` outside any graphical session.
pub fn detect() -> Option<Session> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    detect_from(
        var("XDG_CURRENT_DESKTOP").as_deref(),
        var("WAYLAND_DISPLAY").is_some(),
        var("DISPLAY").is_some(),
    )
}

pub fn detect_from(current: Option<&str>, wayland: bool, x11: bool) -> Option<Session> {
    let names: Vec<String> = current
        .unwrap_or_default()
        .split(':')
        .map(str::to_ascii_uppercase)
        .collect();
    let has = |n: &str| names.iter().any(|x| x == n);
    if has("GNOME") {
        return Some(Session::Desktop(Desktop::Gnome));
    }
    if has("KDE") {
        return Some(Session::Desktop(Desktop::Plasma));
    }
    if has("COSMIC") {
        return Some(Session::Desktop(Desktop::Cosmic));
    }
    if wayland {
        Some(Session::Awww)
    } else if x11 {
        Some(Session::X11Root)
    } else {
        None
    }
}

/// What `apply` did.
#[derive(Debug, Clone, Serialize)]
pub struct Applied {
    pub session: Session,
    /// `image`, or `fill` when the image could not be shown.
    pub shown: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<PathBuf>,
    pub fill: String,
    pub detail: String,
}

/// The first of `names` found on PATH.
fn on_path(names: &[&'static str]) -> Option<&'static str> {
    let path = std::env::var_os("PATH")?;
    names
        .iter()
        .copied()
        .find(|n| std::env::split_paths(&path).any(|d| d.join(n).is_file()))
}

fn run(bin: &Path, args: &[&str]) -> Result<()> {
    let out = Command::new(bin)
        .args(args)
        .output()
        .with_context(|| format!("cannot run {}", bin.display()))?;
    if out.status.success() {
        Ok(())
    } else {
        bail!(
            "{} {}: {}",
            bin.display(),
            args.join(" "),
            desktops::proc_error(&out)
        )
    }
}

fn awww(
    image: Option<&Path>,
    fill_hex: &str,
    explicit: Option<&Path>,
) -> Result<(&'static str, String)> {
    let bin = if let Some(b) = explicit {
        b.to_path_buf()
    } else {
        PathBuf::from(on_path(&["awww", "swww"]).context("neither awww nor swww is on PATH")?)
    };
    let bin = bin.as_path();
    let name = bin
        .file_name()
        .map_or_else(|| "awww".into(), |n| n.to_string_lossy().into_owned());
    let deadline = Instant::now() + DAEMON_WAIT;
    while run(bin, &["query"]).is_err() {
        if Instant::now() >= deadline {
            bail!(
                "{name}-daemon did not answer within {} s; is it running?",
                DAEMON_WAIT.as_secs()
            );
        }
        std::thread::sleep(DAEMON_POLL);
    }
    if let Some(img) = image {
        let path = img.to_string_lossy();
        match run(bin, &["img", &path]) {
            Ok(()) => return Ok(("image", format!("{name} img"))),
            Err(e) => {
                run(bin, &["clear", fill_hex.trim_start_matches('#')])?;
                return Ok(("fill", format!("{e:#}; filled instead")));
            }
        }
    }
    run(bin, &["clear", fill_hex.trim_start_matches('#')])?;
    Ok(("fill", format!("{name} clear")))
}

fn x11(image: Option<&Path>, fill: (u8, u8, u8)) -> Result<(&'static str, String)> {
    let decoded = image.map(decode).transpose();
    match decoded {
        Ok(Some(img)) => {
            let mons = crate::x11::set_root(Some(&img), fill)?;
            Ok(("image", format!("X11 root, {} monitor(s)", mons.len())))
        }
        Ok(None) => {
            crate::x11::set_root(None, fill)?;
            Ok(("fill", "X11 root".to_owned()))
        }
        Err(e) => {
            crate::x11::set_root(None, fill)?;
            Ok(("fill", format!("{e:#}; filled instead")))
        }
    }
}

/// `rrggbb` or `#rrggbb` → `#rrggbb`.
pub fn normalize_hex(s: &str) -> String {
    let s = s.trim();
    if s.starts_with('#') {
        s.to_owned()
    } else {
        format!("#{s}")
    }
}

pub fn decode(path: &Path) -> Result<image::DynamicImage> {
    image::ImageReader::open(path)
        .with_context(|| format!("cannot open {}", path.display()))?
        .with_guessed_format()
        .with_context(|| format!("cannot read {}", path.display()))?
        .decode()
        .with_context(|| format!("cannot decode {}", path.display()))
}

/// Show `image` (or only `fill`, `#rrggbb`) in `session`.
/// `awww_bin` is the awww (or swww) binary to drive; `None` searches PATH.
pub fn apply(
    session: Session,
    image: Option<&Path>,
    fill_hex: &str,
    awww_bin: Option<&Path>,
    dry_run: bool,
) -> Result<Applied> {
    // Accept `rrggbb` too: some configs (Margo's) read `#` as a comment.
    let fill_hex = &normalize_hex(fill_hex);
    let fill = crate::theme::parse_hex(fill_hex)
        .with_context(|| format!("'{fill_hex}' is not a #rrggbb colour"))?;
    let base = Applied {
        session,
        shown: if image.is_some() { "image" } else { "fill" },
        image: image.map(Path::to_path_buf),
        fill: fill_hex.to_owned(),
        detail: String::new(),
    };
    // The same refusal a real run gives, so `--dry-run` predicts it.
    if matches!(session, Session::Desktop(_)) && image.is_none() {
        bail!("this desktop has no solid-colour mode in Cyclorama; give an image");
    }
    if dry_run {
        return Ok(Applied {
            detail: "planned".into(),
            ..base
        });
    }
    let (shown, detail) = match session {
        Session::Awww => awww(image, fill_hex, awww_bin)?,
        Session::X11Root => x11(image, fill)?,
        Session::Desktop(d) => {
            let img = image
                .context("this desktop has no solid-colour mode in Cyclorama; give an image")?;
            let change = desktops::write(d, img, false);
            if change.outcome != "written" {
                bail!("{}: {}", change.target, change.detail);
            }
            ("image", change.detail)
        }
    };
    Ok(Applied {
        shown,
        detail,
        ..base
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_sessions() {
        assert_eq!(detect_from(Some("niri"), true, false), Some(Session::Awww));
        assert_eq!(
            detect_from(Some("LeftWM"), false, true),
            Some(Session::X11Root)
        );
        assert_eq!(
            detect_from(Some("ubuntu:GNOME"), true, true),
            Some(Session::Desktop(Desktop::Gnome))
        );
        assert_eq!(
            detect_from(Some("KDE"), false, true),
            Some(Session::Desktop(Desktop::Plasma))
        );
        assert_eq!(
            detect_from(Some("COSMIC"), true, false),
            Some(Session::Desktop(Desktop::Cosmic))
        );
        assert_eq!(detect_from(None, false, false), None);
    }
}

// Rust guideline compliant 2026-05-18
