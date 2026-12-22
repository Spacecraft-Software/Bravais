// SPDX-License-Identifier: GPL-3.0-or-later
//
// Desktop entries: parsing one, rewriting one, and scanning every
// `applications` directory the way the menus do.
//
// The rule that makes this tool possible is the Desktop Entry Specification's
// precedence: `$XDG_DATA_HOME/applications` beats every `$XDG_DATA_DIRS`
// directory for the same desktop file ID. A file there with `NoDisplay=true`
// therefore hides a read-only entry (Nix store, Flatpak export) in every
// desktop, without touching the package.
//
// Files this tool writes carry `X-Steelbore-Menu`, so a scan looks *through*
// them to the entry they cover.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

/// Marks a file this tool wrote; the value is `hidden` or `shown`.
pub const MARK: &str = "X-Steelbore-Menu";

/// `$XDG_CURRENT_DESKTOP` of each Bravais session. Two entries that share a
/// name are duplicates only if one of these shows both.
pub const DESKTOPS: [&str; 6] = ["GNOME", "KDE", "COSMIC", "niri", "margo:mango", "leftwm"];

/// `applications` may hold subdirectories (`kde/foo.desktop` is
/// `kde-foo.desktop`). Nothing real nests deeper; the bound stops a symlink
/// loop.
const MAX_DEPTH: usize = 4;

/// The keys of the `[Desktop Entry]` group this tool reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fields {
    pub kind: String,
    pub name: String,
    pub exec: String,
    pub try_exec: Option<String>,
    pub wm_class: Option<String>,
    pub only_show_in: Vec<String>,
    pub not_show_in: Vec<String>,
    pub no_display: bool,
    pub hidden: bool,
    pub mark: Option<String>,
}

fn list(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Read the `[Desktop Entry]` group. Localised keys (`Name[ar]`) and the
/// groups of desktop actions are skipped.
pub fn parse(text: &str) -> Fields {
    let mut f = Fields::default();
    let mut in_main = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Type" => value.clone_into(&mut f.kind),
            "Name" => value.clone_into(&mut f.name),
            "Exec" => value.clone_into(&mut f.exec),
            "TryExec" if !value.is_empty() => f.try_exec = Some(value.to_owned()),
            "StartupWMClass" if !value.is_empty() => f.wm_class = Some(value.to_owned()),
            "OnlyShowIn" => f.only_show_in = list(value),
            "NotShowIn" => f.not_show_in = list(value),
            "NoDisplay" => f.no_display = value == "true",
            "Hidden" => f.hidden = value == "true",
            MARK => f.mark = Some(value.to_owned()),
            _ => {}
        }
    }
    f
}

/// What a file written over an entry does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    /// Out of every menu. `keep_mime` leaves its file associations in place,
    /// for an entry the user made a default handler.
    Hidden { keep_mime: bool },
    /// In every desktop's menu, whatever `OnlyShowIn`/`NotShowIn` said.
    Shown,
}

/// The text of a covering file: the entry itself with a few keys changed, so
/// its icon, window matching and any panel pin keep working.
pub fn render(text: &str, cover: Cover) -> String {
    let drop: &[&str] = match cover {
        Cover::Hidden { keep_mime: true } => &["NoDisplay", "Hidden", MARK],
        Cover::Hidden { keep_mime: false } => &["NoDisplay", "Hidden", "MimeType", MARK],
        Cover::Shown => &["NoDisplay", "Hidden", "OnlyShowIn", "NotShowIn", MARK],
    };
    let added = match cover {
        Cover::Hidden { .. } => format!("NoDisplay=true\n{MARK}=hidden\n"),
        Cover::Shown => format!("{MARK}=shown\n"),
    };
    let mut out = String::with_capacity(text.len() + added.len());
    let mut in_main = false;
    let mut done = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_main = trimmed == "[Desktop Entry]";
            out.push_str(line);
            out.push('\n');
            if in_main && !done {
                out.push_str(&added);
                done = true;
            }
            continue;
        }
        let key = trimmed.split_once('=').map(|(k, _)| k.trim());
        if in_main && key.is_some_and(|k| drop.contains(&k)) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Where an entry comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// Nix, or a Home Manager link in the user's own directory.
    Nix,
    Guix,
    Flatpak,
    /// A loose file: written by hand, by an `AppImage` or by a browser.
    User,
    Other,
}

/// One application as the menus see it, with this tool's own files looked
/// through.
#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub path: PathBuf,
    pub origin: Origin,
    pub text: String,
    pub fields: Fields,
}

/// Whether a user-directory path can be covered. A link there is Home
/// Manager's: replacing it would make the next activation fail.
pub fn is_link(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.file_type().is_symlink())
}

impl Entry {
    fn new(id: String, path: PathBuf, text: String, user_dir: &Path) -> Self {
        let origin = origin_of(&path, user_dir);
        let fields = parse(&text);
        Self {
            id,
            path,
            origin,
            text,
            fields,
        }
    }

    /// Whether a menu running as `desktop` (an `XDG_CURRENT_DESKTOP` value,
    /// possibly colon-separated) shows it. `TryExec` is judged by the caller.
    pub fn shown_in(&self, desktop: &str) -> bool {
        let f = &self.fields;
        if f.kind != "Application" || f.no_display || f.hidden || f.name.is_empty() {
            return false;
        }
        // Spec: the first desktop name either list mentions decides.
        for d in desktop.split(':') {
            if f.only_show_in.iter().any(|x| x == d) {
                return true;
            }
            if f.not_show_in.iter().any(|x| x == d) {
                return false;
            }
        }
        f.only_show_in.is_empty()
    }

    pub fn desktops(&self) -> Vec<&'static str> {
        DESKTOPS.into_iter().filter(|d| self.shown_in(d)).collect()
    }
}

fn origin_of(path: &Path, user_dir: &Path) -> Origin {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = path.to_string_lossy();
    if real.starts_with("/nix/store") {
        Origin::Nix
    } else if real.starts_with("/gnu/store") {
        Origin::Guix
    } else if text.contains("/flatpak/exports/") {
        Origin::Flatpak
    } else if path.starts_with(user_dir) {
        Origin::User
    } else {
        Origin::Other
    }
}

/// A desktop file ID that is safe to use as a file name.
pub fn valid_id(id: &str) -> bool {
    id.len() > ".desktop".len()
        && id.len() <= 255
        && id.ends_with(".desktop")
        && !id.starts_with('.')
        && !id.contains('/')
        && !id.chars().any(char::is_control)
}

fn collect(dir: &Path, prefix: &str, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = read.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if depth < MAX_DEPTH {
                collect(&path, &format!("{prefix}{name}-"), depth + 1, out);
            }
            continue;
        }
        let id = format!("{prefix}{name}");
        if valid_id(&id) {
            out.push((id, path));
        }
    }
}

/// Every entry under `dirs` (highest precedence first; `dirs[0]` is the
/// user's own). `backups` maps an ID to the user's original file this tool
/// set aside when it covered it, which then stands in for the entry.
pub fn scan(dirs: &[PathBuf], backups: &BTreeMap<String, PathBuf>) -> BTreeMap<String, Entry> {
    let mut found = BTreeMap::new();
    let Some(user_dir) = dirs.first() else {
        return found;
    };
    let mut seen_dirs = HashSet::new();
    for (index, dir) in dirs.iter().enumerate() {
        // XDG_DATA_DIRS repeats directories, some through links.
        let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.clone());
        if index > 0 && !seen_dirs.insert(real) {
            continue;
        }
        let mut files = Vec::new();
        collect(dir, "", 0, &mut files);
        for (id, path) in files {
            if found.contains_key(&id) {
                continue;
            }
            // Not UTF-8, or a dangling link: no menu shows it either.
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let entry = Entry::new(id.clone(), path, text, user_dir);
            if index == 0 && entry.fields.mark.is_some() {
                continue;
            }
            found.insert(id, entry);
        }
        if index == 0 {
            for (id, path) in backups {
                if found.contains_key(id) {
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(path) {
                    let mut entry = Entry::new(id.clone(), path.clone(), text, user_dir);
                    entry.origin = Origin::User;
                    found.insert(id.clone(), entry);
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# c\n[Desktop Entry]\nType=Application\nName=X\nName[ar]=Y\nExec=x\nMimeType=a/b;\nNotShowIn=KDE;\n\n[Desktop Action new]\nName=New\nNoDisplay=true\n";

    fn entry(extra: &str) -> Entry {
        let text = format!("[Desktop Entry]\nType=Application\nName=X\nExec=x\n{extra}\n");
        Entry::new(
            "x.desktop".to_owned(),
            PathBuf::from("/x.desktop"),
            text,
            Path::new("/u"),
        )
    }

    #[test]
    fn only_the_main_group_is_read() {
        let f = parse(TEXT);
        assert_eq!((f.name.as_str(), f.no_display), ("X", false));
        assert_eq!(f.not_show_in, ["KDE"]);
    }

    #[test]
    fn hiding_changes_only_the_keys_it_must() {
        let hidden = render(TEXT, Cover::Hidden { keep_mime: false });
        let f = parse(&hidden);
        assert!(f.no_display);
        assert_eq!(f.mark.as_deref(), Some("hidden"));
        assert!(!hidden.contains("MimeType"));
        assert!(hidden.contains("Name[ar]=Y"));
        assert!(hidden.contains("[Desktop Action new]\nName=New\nNoDisplay=true"));
        assert!(render(TEXT, Cover::Hidden { keep_mime: true }).contains("MimeType=a/b;"));
        // Rendering a rendered file changes nothing more.
        assert_eq!(render(&hidden, Cover::Hidden { keep_mime: false }), hidden);
    }

    #[test]
    fn showing_lifts_the_desktop_limits() {
        let f = parse(&render(TEXT, Cover::Shown));
        assert!(f.not_show_in.is_empty() && !f.no_display);
    }

    #[test]
    fn desktop_limits_follow_the_spec() {
        assert_eq!(entry("").desktops().len(), DESKTOPS.len());
        assert_eq!(entry("OnlyShowIn=leftwm;").desktops(), ["leftwm"]);
        assert!(!entry("NotShowIn=leftwm;").shown_in("leftwm"));
        assert!(entry("OnlyShowIn=mango;").shown_in("margo:mango"));
        assert!(entry("NoDisplay=true").desktops().is_empty());
    }

    #[test]
    fn an_id_cannot_leave_the_directory() {
        assert!(valid_id("Ion Fury.desktop"));
        for bad in ["../x.desktop", ".desktop", "x", "a\n.desktop", ".x.desktop"] {
            assert!(!valid_id(bad), "{bad:?}");
        }
    }
}
