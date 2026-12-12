// SPDX-License-Identifier: GPL-3.0-or-later
//
// The image library: the directory lib/wallpaper.nix `dir` names. `list`
// reads it, the picker browses it, and `set` copies an outside image into it
// so every desktop points at one stable path.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use serde::Serialize;

use crate::config::{self, EXTENSIONS};

#[derive(Debug, Clone, Serialize)]
pub struct Image {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// The image lib/wallpaper.nix names.
    pub configured: bool,
}

pub fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Every image in `dir`, sorted by name. Reading the header of each for its
/// size is serial: a library holds tens of files and the header read is
/// microseconds, so a thread pool would cost more than it saves (Standard
/// §3.2: concurrency only where it advances performance).
pub fn list(dir: &Path, configured: Option<&Path>) -> Result<Vec<Image>> {
    let entries =
        std::fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))?;
    let mut out: Vec<Image> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_image(p))
        .map(|path| {
            let dims = image::image_dimensions(&path).ok();
            Image {
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                bytes: std::fs::metadata(&path).map_or(0, |m| m.len()),
                width: dims.map(|d| d.0),
                height: dims.map(|d| d.1),
                configured: configured == Some(path.as_path()),
                path,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// How an image reached the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    AlreadyThere,
    Copied,
}

/// Ensure `src` is in the library; returns its path there. A different file
/// already holding the name is a conflict, never overwritten. Under
/// `dry_run` every check runs and nothing is copied.
pub fn place(src: &Path, library: &Path, dry_run: bool) -> Result<(PathBuf, Placed), PlaceError> {
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or(PlaceError::NoName)?;
    config::check_name(&name).map_err(|e| PlaceError::BadName(e.to_string()))?;
    let dest = library.join(&name);
    let canon = |p: &Path| std::fs::canonicalize(p).ok();
    if canon(src).is_some() && canon(src) == canon(&dest) {
        return Ok((dest, Placed::AlreadyThere));
    }
    if dest.exists() {
        return if same_content(src, &dest) {
            Ok((dest, Placed::AlreadyThere))
        } else {
            Err(PlaceError::Conflict(dest))
        };
    }
    if dry_run {
        return Ok((dest, Placed::Copied));
    }
    std::fs::create_dir_all(library).map_err(|e| PlaceError::Io(e.to_string()))?;
    // `create_new`: if another run created the name since the check above,
    // this fails instead of overwriting it.
    let copied = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .and_then(|mut out| {
            let mut input = std::fs::File::open(src)?;
            std::io::copy(&mut input, &mut out)?;
            out.sync_all()
        });
    match copied {
        Ok(()) => Ok((dest, Placed::Copied)),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            if same_content(src, &dest) {
                Ok((dest, Placed::AlreadyThere))
            } else {
                Err(PlaceError::Conflict(dest))
            }
        }
        Err(e) => {
            let _ = std::fs::remove_file(&dest);
            Err(PlaceError::Io(format!(
                "cannot copy into {}: {e}",
                dest.display()
            )))
        }
    }
}

fn same_content(a: &Path, b: &Path) -> bool {
    match (std::fs::read(a), std::fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

#[derive(Debug)]
pub enum PlaceError {
    NoName,
    BadName(String),
    Conflict(PathBuf),
    Io(String),
}

impl std::fmt::Display for PlaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoName => write!(f, "the image path has no file name"),
            Self::BadName(m) | Self::Io(m) => write!(f, "{m}"),
            Self::Conflict(p) => write!(
                f,
                "a different image is already in the library as {}",
                p.display()
            ),
        }
    }
}

impl std::error::Error for PlaceError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_filter_ignores_case() {
        assert!(is_image(Path::new("a.JPG")));
        assert!(is_image(Path::new("a.webp")));
        assert!(!is_image(Path::new("a.gif")));
        assert!(!is_image(Path::new("noext")));
    }
}

// Rust guideline compliant 2026-05-18
