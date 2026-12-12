// SPDX-License-Identifier: GPL-3.0-or-later
//
// The three desktops that keep their wallpaper in their own settings: GNOME
// (dconf, through `gsettings`), Plasma (appletsrc, or the live
// `plasma-apply-wallpaperimage` while plasmashell runs) and COSMIC (a RON file
// cosmic-bg watches). Niri, Margo and LeftWM read lib/wallpaper.nix at login
// instead; config.rs owns that.
//
// Every file edit is a pure text transform with a unit test, applied with an
// atomic replace. Subprocesses get argv arrays, never a shell string.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, bail};
use serde::Serialize;

use crate::config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Desktop {
    Gnome,
    Plasma,
    Cosmic,
}

impl Desktop {
    pub const ALL: [Self; 3] = [Self::Gnome, Self::Plasma, Self::Cosmic];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Gnome => "gnome",
            Self::Plasma => "plasma",
            Self::Cosmic => "cosmic",
        }
    }
}

/// What one desktop shows, as far as its settings say.
#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub desktop: Desktop,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<PathBuf>,
    /// Where the answer came from (a file, or `gsettings`).
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The result of writing one desktop's setting.
#[derive(Debug, Clone, Serialize)]
pub struct Change {
    pub target: String,
    /// `written`, `skipped`, `failed`, or `planned` under `--dry-run`.
    pub outcome: &'static str,
    pub detail: String,
}

impl Change {
    fn new(target: &str, outcome: &'static str, detail: impl Into<String>) -> Self {
        Self {
            target: target.to_owned(),
            outcome,
            detail: detail.into(),
        }
    }
}

/// A failed subprocess's message: stderr, else stdout (where
/// plasma-apply-wallpaperimage reports), else the exit status.
pub fn proc_error(o: &std::process::Output) -> String {
    let pick = |b: &[u8]| String::from_utf8_lossy(b).trim().to_owned();
    let (err, out) = (pick(&o.stderr), pick(&o.stdout));
    if !err.is_empty() {
        err
    } else if !out.is_empty() {
        out
    } else {
        format!("exited with {}", o.status)
    }
}

// --- file URIs -------------------------------------------------------------

/// `file://` URI for an absolute path, percent-encoding every byte outside
/// RFC 3986's unreserved set and `/`.
pub fn file_uri(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// The path a `file://` URI names (or the string itself when it is a bare
/// path). `None` for another scheme or a broken escape.
pub fn uri_path(uri: &str) -> Option<PathBuf> {
    let Some(rest) = uri.strip_prefix("file://") else {
        return uri.starts_with('/').then(|| PathBuf::from(uri));
    };
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8(out).ok().map(PathBuf::from)
}

// --- GNOME -----------------------------------------------------------------

const GNOME_SCHEMA: &str = "org.gnome.desktop.background";
/// Both keys: GNOME shows `picture-uri-dark` under the dark style, which
/// Bravais always uses, so setting only `picture-uri` would look like a no-op.
const GNOME_KEYS: [&str; 2] = ["picture-uri", "picture-uri-dark"];

/// `'file:///x'` (the `GVariant` string form gsettings prints) → the inner string.
pub fn gvariant_string(s: &str) -> Option<&str> {
    s.trim().strip_prefix('\'')?.strip_suffix('\'')
}

fn gnome_status() -> Status {
    let source = "gsettings".to_owned();
    let out = Command::new("gsettings")
        .args(["get", GNOME_SCHEMA, "picture-uri-dark"])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let text = String::from_utf8_lossy(&o.stdout);
            Status {
                desktop: Desktop::Gnome,
                image: gvariant_string(&text).and_then(uri_path),
                source,
                note: None,
            }
        }
        _ => Status {
            desktop: Desktop::Gnome,
            image: None,
            source,
            note: Some("gsettings is unavailable or the schema is not installed".into()),
        },
    }
}

/// Whether GNOME's background schema is installed. `gsettings` often is
/// (it ships with glib) while GNOME is not, and a `set` would then fail.
fn gnome_schema_present() -> Result<bool, std::io::Error> {
    Command::new("gsettings")
        .args(["list-keys", GNOME_SCHEMA])
        .output()
        .map(|o| o.status.success())
}

fn gnome_write(image: &Path, dry_run: bool) -> Change {
    let uri = file_uri(image);
    match gnome_schema_present() {
        Ok(true) => {}
        Ok(false) => {
            return Change::new(
                "gnome",
                "skipped",
                "GNOME's background schema is not installed",
            );
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Change::new("gnome", "skipped", "gsettings is not installed");
        }
        Err(e) => return Change::new("gnome", "failed", format!("gsettings: {e}")),
    }
    if dry_run {
        return Change::new(
            "gnome",
            "planned",
            format!("gsettings set {GNOME_SCHEMA} picture-uri[-dark] '{uri}'"),
        );
    }
    let mut calls: Vec<Vec<&str>> = GNOME_KEYS
        .iter()
        .map(|k| vec!["set", GNOME_SCHEMA, k, uri.as_str()])
        .collect();
    calls.push(vec!["set", GNOME_SCHEMA, "picture-options", "zoom"]);
    for args in calls {
        match Command::new("gsettings").args(&args).output() {
            Ok(o) if o.status.success() => {}
            Ok(o) => return Change::new("gnome", "failed", proc_error(&o)),
            Err(e) => return Change::new("gnome", "failed", format!("gsettings: {e}")),
        }
    }
    Change::new("gnome", "written", uri)
}

// --- Plasma ----------------------------------------------------------------

fn plasma_rc() -> Result<PathBuf> {
    Ok(xdg_config()?.join("plasma-org.kde.plasma.desktop-appletsrc"))
}

/// A desktop containment's image-wallpaper settings group:
/// `[Containments][N][Wallpaper][org.kde.image][General]`.
fn is_plasma_image_group(header: &str) -> bool {
    let Some(rest) = header.trim().strip_prefix("[Containments][") else {
        return false;
    };
    let Some((n, tail)) = rest.split_once(']') else {
        return false;
    };
    !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit())
        && tail == "[Wallpaper][org.kde.image][General]"
}

/// Every `Image=` the desktop containments name.
pub fn plasma_images(text: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with('[') {
            inside = is_plasma_image_group(line);
        } else if inside && let Some(v) = line.strip_prefix("Image=") {
            out.push(v.to_owned());
        }
    }
    out
}

/// Set `Image=<uri>` in every desktop containment's image group, adding the
/// key to a group that lacks it. Returns the new text and how many groups
/// were set; zero means Plasma has not created a desktop containment yet.
pub fn plasma_set_image(text: &str, uri: &str) -> (String, usize) {
    let mut out = String::with_capacity(text.len() + uri.len());
    let mut inside = false;
    let mut pending = false; // in a group, its Image= not seen yet
    let mut count = 0usize;
    let close = |out: &mut String, pending: &mut bool, count: &mut usize| {
        if *pending {
            // Insert before the trailing blank line that separates groups.
            let trimmed_len = out.trim_end_matches('\n').len();
            let tail = out.split_off(trimmed_len);
            out.push_str("\nImage=");
            out.push_str(uri);
            out.push_str(&tail);
            if tail.is_empty() {
                out.push('\n');
            }
            *count += 1;
            *pending = false;
        }
    };
    for line in text.split_inclusive('\n') {
        if line.starts_with('[') {
            close(&mut out, &mut pending, &mut count);
            inside = is_plasma_image_group(line.trim_end());
            pending = inside;
            out.push_str(line);
        } else if inside && line.starts_with("Image=") {
            out.push_str("Image=");
            out.push_str(uri);
            out.push('\n');
            pending = false;
            count += 1;
        } else {
            out.push_str(line);
        }
    }
    close(&mut out, &mut pending, &mut count);
    (out, count)
}

fn plasma_status() -> Status {
    let rc = plasma_rc().ok();
    let source = rc
        .as_ref()
        .map_or_else(String::new, |p| p.display().to_string());
    let text = rc.as_deref().and_then(|p| std::fs::read_to_string(p).ok());
    let Some(text) = text else {
        return Status {
            desktop: Desktop::Plasma,
            image: None,
            source,
            note: Some("no appletsrc yet: Plasma has not been started".into()),
        };
    };
    let images = plasma_images(&text);
    let mut distinct: Vec<&String> = images.iter().collect();
    distinct.sort_unstable();
    distinct.dedup();
    Status {
        desktop: Desktop::Plasma,
        image: images.first().and_then(|u| uri_path(u)),
        source,
        note: (distinct.len() > 1)
            .then(|| format!("{} desktops show different images", distinct.len())),
    }
}

/// True when a process whose command name is `name` runs (read from /proc,
/// no `pgrep` dependency).
pub fn process_running(name: &str) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    // Only this user's processes: another user's plasmashell says nothing
    // about the session Cyclorama runs in.
    let Ok(me) = std::fs::metadata("/proc/self").map(|m| m.uid()) else {
        return false;
    };
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return false;
    };
    dir.filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .bytes()
                .all(|b| b.is_ascii_digit())
        })
        .filter(|e| e.metadata().is_ok_and(|m| m.uid() == me))
        .any(|e| std::fs::read_to_string(e.path().join("comm")).is_ok_and(|c| c.trim_end() == name))
}

fn plasma_write(image: &Path, dry_run: bool) -> Change {
    let uri = file_uri(image);
    // While plasmashell runs it owns appletsrc and would overwrite an edit
    // on exit, so go through its own tool instead.
    if process_running("plasmashell") {
        if dry_run {
            return Change::new(
                "plasma",
                "planned",
                format!("plasma-apply-wallpaperimage {}", image.display()),
            );
        }
        return match Command::new("plasma-apply-wallpaperimage")
            .arg(image)
            .output()
        {
            Ok(o) if o.status.success() => {
                Change::new("plasma", "written", "via plasma-apply-wallpaperimage")
            }
            Ok(o) => Change::new("plasma", "failed", proc_error(&o)),
            Err(e) => Change::new(
                "plasma",
                "failed",
                format!("plasma-apply-wallpaperimage: {e}"),
            ),
        };
    }
    let rc = match plasma_rc() {
        Ok(p) => p,
        Err(e) => return Change::new("plasma", "failed", e.to_string()),
    };
    let Ok(text) = std::fs::read_to_string(&rc) else {
        return Change::new(
            "plasma",
            "skipped",
            "no appletsrc yet: Plasma has not been started",
        );
    };
    let (new, count) = plasma_set_image(&text, &uri);
    if count == 0 {
        return Change::new(
            "plasma",
            "skipped",
            "appletsrc has no image-wallpaper desktop yet",
        );
    }
    if dry_run {
        return Change::new(
            "plasma",
            "planned",
            format!("set Image= in {count} group(s) of {}", rc.display()),
        );
    }
    match config::atomic_write(&rc, &new) {
        Ok(()) => Change::new(
            "plasma",
            "written",
            format!("{count} desktop(s) in {}", rc.display()),
        ),
        Err(e) => Change::new("plasma", "failed", format!("{e:#}")),
    }
}

// --- COSMIC ----------------------------------------------------------------

fn cosmic_dir() -> Result<PathBuf> {
    Ok(xdg_config()?.join("cosmic/com.system76.CosmicBackground/v1"))
}

/// The `source: Path("...")` of cosmic-bg's `all` entry.
pub fn cosmic_source(text: &str) -> Option<String> {
    let start = text.find("source: Path(\"")? + "source: Path(\"".len();
    let rest = text.get(start..)?;
    rest.find("\")")
        .and_then(|end| rest.get(..end))
        .map(str::to_owned)
}

/// Replace the whole value of the `source:` field — which COSMIC Settings
/// may have written over several lines (`Color(Gradient(( ... )))`) — with
/// `Path("<path>")`. `None` when the file has no `source:` field.
pub fn cosmic_set_source(text: &str, path: &str) -> Option<String> {
    let key = text
        .match_indices("source:")
        .map(|(at, _)| at)
        .find(|&at| {
            text[..at]
                .trim_end_matches([' ', '\t'])
                .ends_with(['\n', '('])
                || at == 0
        })?;
    let value_start = key + "source:".len();
    let end = value_end(text, value_start)?;
    let mut out = String::with_capacity(text.len() + path.len());
    out.push_str(&text[..value_start]);
    out.push_str(" Path(\"");
    out.push_str(path);
    out.push_str("\")");
    out.push_str(&text[end..]);
    Some(out)
}

/// The byte offset where a RON value starting at `start` ends: the first
/// top-level `,` or the `)` closing the enclosing struct, with nested
/// brackets and string literals skipped. `None` when it never ends.
fn value_end(text: &str, start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_str = false;
    let mut escaped = false;
    for (off, c) in text.get(start..)?.char_indices() {
        if in_str {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' | ',' if depth == 0 => return Some(start + off),
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// A fresh `all` entry, with cosmic-bg's own defaults beside the image.
pub fn cosmic_default(path: &str) -> String {
    format!(
        "(\n    output: \"all\",\n    source: Path(\"{path}\"),\n    filter_by_theme: true,\n    rotation_frequency: 300,\n    filter_method: Lanczos,\n    scaling_mode: Zoom,\n    sampling_method: Alphanumeric,\n)"
    )
}

fn cosmic_status() -> Status {
    let file = cosmic_dir().map(|d| d.join("all")).ok();
    let source = file
        .as_ref()
        .map_or_else(String::new, |p| p.display().to_string());
    match file
        .as_deref()
        .and_then(|p| std::fs::read_to_string(p).ok())
    {
        Some(text) => Status {
            desktop: Desktop::Cosmic,
            image: cosmic_source(&text).map(PathBuf::from),
            source,
            note: None,
        },
        None => Status {
            desktop: Desktop::Cosmic,
            image: None,
            source,
            note: Some("no cosmic-bg entry yet: COSMIC shows its default".into()),
        },
    }
}

fn cosmic_write(image: &Path, dry_run: bool) -> Change {
    let dir = match cosmic_dir() {
        Ok(d) => d,
        Err(e) => return Change::new("cosmic", "failed", e.to_string()),
    };
    let file = dir.join("all");
    let path = image.to_string_lossy();
    let new = match std::fs::read_to_string(&file) {
        Ok(text) => match cosmic_set_source(&text, &path) {
            Some(t) => t,
            None => {
                return Change::new(
                    "cosmic",
                    "failed",
                    format!(
                        "{} has no source: field Cyclorama can replace",
                        file.display()
                    ),
                );
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => cosmic_default(&path),
        Err(e) => return Change::new("cosmic", "failed", format!("{}: {e}", file.display())),
    };
    if dry_run {
        return Change::new(
            "cosmic",
            "planned",
            format!("source: Path(\"{path}\") in {}", file.display()),
        );
    }
    // `same-on-all = true` makes the `all` entry apply to every output.
    let result = config::atomic_write(&file, &new)
        .and_then(|()| config::atomic_write(&dir.join("same-on-all"), "true"));
    match result {
        Ok(()) => Change::new("cosmic", "written", file.display().to_string()),
        Err(e) => Change::new("cosmic", "failed", format!("{e:#}")),
    }
}

// --- dispatch --------------------------------------------------------------

fn xdg_config() -> Result<PathBuf> {
    match std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        Some(v) => Ok(PathBuf::from(v)),
        None => Ok(config::home()?.join(".config")),
    }
}

pub fn status(d: Desktop) -> Status {
    match d {
        Desktop::Gnome => gnome_status(),
        Desktop::Plasma => plasma_status(),
        Desktop::Cosmic => cosmic_status(),
    }
}

pub fn write(d: Desktop, image: &Path, dry_run: bool) -> Change {
    if let Err(e) = check_path(image) {
        return Change::new(d.name(), "failed", e.to_string());
    }
    match d {
        Desktop::Gnome => gnome_write(image, dry_run),
        Desktop::Plasma => plasma_write(image, dry_run),
        Desktop::Cosmic => cosmic_write(image, dry_run),
    }
}

/// Refuse a path no desktop config can hold unescaped (RON and the INI-like
/// appletsrc have no quoting Cyclorama could rely on).
pub fn check_path(image: &Path) -> Result<()> {
    let s = image
        .to_str()
        .context("the image path is not valid UTF-8")?;
    if s.chars().any(|c| c.is_control() || matches!(c, '"' | '\\')) {
        bail!("the image path {s:?} contains a quote, backslash or control character");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_uris_round_trip() {
        let p = Path::new("/home/u/Pictures/My Wall (1).jpeg");
        let uri = file_uri(p);
        assert_eq!(uri, "file:///home/u/Pictures/My%20Wall%20%281%29.jpeg");
        assert_eq!(uri_path(&uri).as_deref(), Some(p));
        assert_eq!(
            uri_path("/bare/path.png").as_deref(),
            Some(Path::new("/bare/path.png"))
        );
        assert!(uri_path("https://example.org/x.png").is_none());
        assert!(uri_path("file:///bad%zz").is_none());
    }

    #[test]
    fn gvariant_strings() {
        assert_eq!(gvariant_string("'file:///a.png'\n"), Some("file:///a.png"));
        assert_eq!(gvariant_string("@as []"), None);
    }

    const RC: &str = "[ActionPlugins][0]\nRightButton;NoModifier=org.kde.contextmenu\n\n[Containments][1][Wallpaper][org.kde.image][General]\nImage=file:///old.png\nSlidePaths=/x/\n\n[Containments][2][Wallpaper][org.kde.image][General]\nSlidePaths=/y/\n\n[Containments][20][Applets][3]\nImage=file:///not-a-wallpaper.png\n";

    #[test]
    fn plasma_reads_only_wallpaper_groups() {
        assert_eq!(plasma_images(RC), vec!["file:///old.png".to_owned()]);
    }

    #[test]
    fn plasma_sets_existing_and_missing_keys() {
        let (out, n) = plasma_set_image(RC, "file:///new.png");
        assert_eq!(n, 2);
        assert_eq!(
            plasma_images(&out),
            vec!["file:///new.png".to_owned(), "file:///new.png".to_owned()]
        );
        assert!(out.contains("Image=file:///not-a-wallpaper.png"));
        assert!(out.contains("SlidePaths=/y/\nImage=file:///new.png\n\n[Containments][20]"));
        let (_, none) = plasma_set_image("[General]\nx=1\n", "file:///n.png");
        assert_eq!(none, 0);
    }

    #[test]
    fn plasma_group_match_is_exact() {
        assert!(is_plasma_image_group(
            "[Containments][12][Wallpaper][org.kde.image][General]"
        ));
        assert!(!is_plasma_image_group(
            "[Containments][][Wallpaper][org.kde.image][General]"
        ));
        assert!(!is_plasma_image_group(
            "[Containments][1][Wallpaper][org.kde.slideshow][General]"
        ));
    }

    #[test]
    fn cosmic_round_trip() {
        let text = cosmic_default("/a/old.jpeg");
        assert_eq!(cosmic_source(&text).as_deref(), Some("/a/old.jpeg"));
        let new = cosmic_set_source(&text, "/b/new.png");
        assert_eq!(
            new.as_deref().and_then(cosmic_source).as_deref(),
            Some("/b/new.png")
        );
        assert!(new.is_some_and(|t| t.contains("scaling_mode: Zoom")));
        assert!(cosmic_set_source("(output: \"all\")", "/x").is_none());
        // A multi-line value COSMIC Settings writes is replaced whole.
        let grad = "(\n    output: \"all\",\n    source: Color(Gradient((\n        colors: [(1.0, 0.0, 0.0)],\n        radius: 180.0,\n    ))),\n    scaling_mode: Zoom,\n)";
        let out = cosmic_set_source(grad, "/w.png").unwrap_or_default();
        assert_eq!(
            out,
            "(\n    output: \"all\",\n    source: Path(\"/w.png\"),\n    scaling_mode: Zoom,\n)"
        );
        // A "source:" inside a string is not the field.
        assert!(cosmic_set_source("(note: \"source: x\")", "/w").is_none());
    }

    #[test]
    fn unsafe_paths_are_refused() {
        assert!(check_path(Path::new("/ok/a b.png")).is_ok());
        assert!(check_path(Path::new("/bad/a\"b.png")).is_err());
    }
}

// Rust guideline compliant 2026-05-18
