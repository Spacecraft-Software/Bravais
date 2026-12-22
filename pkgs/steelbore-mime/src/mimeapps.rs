// SPDX-License-Identifier: GPL-3.0-or-later
//
// The `mimeapps.list` file format (XDG MIME Applications Associations
// specification) and the order in which the files are consulted.
//
// Standard §3.1: no `unwrap`/`expect` on a runtime path; no `unsafe`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The first line of every file this tool writes, and the same line
/// `app now` writes (lib/default-apps.nix `appNow.marker`): the next
/// activation deletes every per-desktop file that starts with it, so the
/// registry stays the only durable choice.
pub const MARKER: &str = "# steelbore app now: the next rebuild removes this file";

/// One parsed `mimeapps.list`: MIME type to desktop ids, in file order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MimeApps {
    pub defaults: BTreeMap<String, Vec<String>>,
    pub added: BTreeMap<String, Vec<String>>,
    pub removed: BTreeMap<String, Vec<String>>,
}

pub fn parse(text: &str) -> MimeApps {
    let mut out = MimeApps::default();
    let mut section: Option<&str> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            section = Some(line);
            continue;
        }
        let Some((mime, ids)) = line.split_once('=') else {
            continue;
        };
        let target = match section {
            Some("[Default Applications]") => &mut out.defaults,
            Some("[Added Associations]") => &mut out.added,
            Some("[Removed Associations]") => &mut out.removed,
            _ => continue,
        };
        let ids = ids
            .split(';')
            .map(str::trim)
            .filter(|i| !i.is_empty())
            .map(str::to_owned);
        target
            .entry(mime.trim().to_owned())
            .or_default()
            .extend(ids);
    }
    out
}

/// A per-desktop override file: the marker, then one default per type.
pub fn render_override(defaults: &BTreeMap<String, Vec<String>>) -> String {
    let mut s = format!("{MARKER}\n[Default Applications]\n");
    for (mime, ids) in defaults {
        s.push_str(mime);
        s.push('=');
        for id in ids {
            s.push_str(id);
            s.push(';');
        }
        s.push('\n');
    }
    s
}

/// True when `text` is a file this tool (or `app now`) owns.
pub fn is_ours(text: &str) -> bool {
    text.lines().next().is_some_and(|l| l == MARKER)
}

/// The lowercased desktop names of `XDG_CURRENT_DESKTOP`.
pub fn desktops(current: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for d in current.unwrap_or("").split(':') {
        let d = d.trim().to_lowercase();
        // `COSMIC:cosmic` names one desktop twice.
        if !d.is_empty() && !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// Every file the specification consults, highest precedence first: per
/// level the desktop-specific files before the generic one; levels are the
/// user config, the system config dirs, then the (deprecated) data dirs.
pub fn search_paths(
    desktops: &[String],
    config_home: &Path,
    config_dirs: &[PathBuf],
    app_dirs: &[PathBuf],
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut level = |dir: &Path| {
        for d in desktops {
            out.push(dir.join(format!("{d}-mimeapps.list")));
        }
        out.push(dir.join("mimeapps.list"));
    };
    level(config_home);
    for d in config_dirs {
        level(d);
    }
    for d in app_dirs {
        level(d);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_and_multiple_ids_parse() {
        let m = parse(
            "# c\n[Default Applications]\napplication/pdf=a.desktop;b.desktop;\n[Added Associations]\ntext/html=x.desktop;\n[Removed Associations]\ntext/html=y.desktop;\n",
        );
        assert_eq!(
            m.defaults["application/pdf"],
            vec!["a.desktop", "b.desktop"]
        );
        assert_eq!(m.added["text/html"], vec!["x.desktop"]);
        assert_eq!(m.removed["text/html"], vec!["y.desktop"]);
    }

    #[test]
    fn an_override_round_trips_and_carries_the_marker() {
        let mut d = BTreeMap::new();
        d.insert("application/pdf".to_owned(), vec!["r.desktop".to_owned()]);
        let text = render_override(&d);
        assert!(is_ours(&text));
        assert_eq!(parse(&text).defaults, d);
    }

    #[test]
    fn a_desktop_named_twice_is_listed_once() {
        assert_eq!(desktops(Some("COSMIC:cosmic")), vec!["cosmic"]);
    }

    #[test]
    fn a_hand_written_file_is_not_ours() {
        assert!(!is_ours("[Default Applications]\n"));
    }

    #[test]
    fn desktop_specific_files_come_before_the_generic_one() {
        let p = search_paths(
            &["kde".to_owned(), "plasma".to_owned()],
            Path::new("/c"),
            &[PathBuf::from("/etc/xdg")],
            &[],
        );
        let s: Vec<_> = p.iter().map(|p| p.display().to_string()).collect();
        assert_eq!(
            s,
            vec![
                "/c/kde-mimeapps.list",
                "/c/plasma-mimeapps.list",
                "/c/mimeapps.list",
                "/etc/xdg/kde-mimeapps.list",
                "/etc/xdg/plasma-mimeapps.list",
                "/etc/xdg/mimeapps.list",
            ]
        );
    }
}
