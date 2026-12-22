// SPDX-License-Identifier: GPL-3.0-or-later
//
// Finding the installed applications and what each one claims to open.
//
// An application is a desktop entry (the XDG Desktop Entry Specification).
// The scan reads `$XDG_DATA_HOME/applications` and every `$XDG_DATA_DIRS`
// `applications` directory, first match winning per id, so it sees nixpkgs
// apps, the Flatpak exports and hand-installed entries alike with no rebuild
// of this tool.
//
// Standard §3.1: no `unwrap`/`expect` on a runtime path; no `unsafe`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// One installed application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// Desktop file id, e.g. `google-chrome.desktop`.
    pub id: String,
    pub name: String,
    /// The `Exec=` line as written.
    pub exec: String,
    /// Every `MimeType=` value, scheme handlers included, in file order.
    pub mimes: Vec<String>,
    pub browser: bool,
}

impl App {
    pub fn claims(&self, mime: &str) -> bool {
        self.mimes.iter().any(|m| m == mime)
    }
}

/// The application directories to scan, highest precedence first.
pub fn data_dirs(
    home_data: Option<&str>,
    data_dirs: Option<&str>,
    home: Option<&str>,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match home_data.filter(|s| !s.is_empty()) {
        Some(d) => dirs.push(PathBuf::from(d)),
        None => {
            if let Some(h) = home.filter(|s| !s.is_empty()) {
                dirs.push(Path::new(h).join(".local/share"));
            }
        }
    }
    let system = data_dirs
        .filter(|s| !s.is_empty())
        .unwrap_or("/usr/local/share:/usr/share");
    dirs.extend(
        system
            .split(':')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from),
    );
    dirs.into_iter().map(|d| d.join("applications")).collect()
}

/// Every application found under `dirs`, in precedence order (directory
/// first, then file name), so the first claimant of a type is the one a
/// cache-order fallback would pick.
pub fn scan(dirs: &[PathBuf]) -> Vec<App> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut found = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
        files.sort();
        for path in files {
            let Some(id) = path
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|n| n.ends_with(".desktop"))
                .map(str::to_owned)
            else {
                continue;
            };
            // A shadowed id stays shadowed even when the winner is hidden:
            // the spec's precedence is per id.
            if !seen.insert(id.clone()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if let Some(app) = parse(&id, &text) {
                found.push(app);
            }
        }
    }
    found
}

/// `Some` for a non-hidden application entry that has an `Exec=`.
pub fn parse(id: &str, text: &str) -> Option<App> {
    let mut in_main = false;
    let (mut kind, mut name, mut exec) = (None, None, None);
    let (mut categories, mut mime) = (String::new(), String::new());
    let mut hidden = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k.trim() {
            "Type" => kind = Some(v.trim().to_owned()),
            "Name" => name = Some(v.trim().to_owned()),
            "Exec" => exec = Some(v.trim().to_owned()),
            "Categories" => v.clone_into(&mut categories),
            "MimeType" => v.clone_into(&mut mime),
            "Hidden" if v.trim() == "true" => hidden = true,
            _ => {}
        }
    }
    let exec = exec?;
    if hidden || kind.as_deref() != Some("Application") {
        return None;
    }
    let mimes: Vec<String> = mime
        .split(';')
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .map(str::to_owned)
        .collect();
    // A Chrome web app (`--app=`) is a window onto one site, not a browser.
    let browser = !exec.contains("--app=")
        && (categories.split(';').any(|c| c == "WebBrowser")
            || mimes.iter().any(|m| m == "x-scheme-handler/https"));
    Some(App {
        id: id.to_owned(),
        name: name.unwrap_or_else(|| id.trim_end_matches(".desktop").to_owned()),
        exec,
        mimes,
        browser,
    })
}

/// Letters and digits only, lowercased: `cosmic-reader`, `Cosmic Reader` and
/// `CosmicReader` compare equal.
fn norm(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Match `query` to an app: the id with or without `.desktop`, or the name,
/// ignoring case and punctuation; failing that, the one app whose name or id
/// starts with the query or whose id ends with it (`cosmic-reader` finds
/// `com.system76.CosmicReader.desktop`).
pub fn find<'a>(list: &'a [App], query: &str) -> Option<&'a App> {
    let q = norm(query.trim().trim_end_matches(".desktop"));
    if q.is_empty() {
        return None;
    }
    let id = |a: &App| norm(a.id.trim_end_matches(".desktop"));
    list.iter()
        .find(|a| id(a) == q || norm(&a.name) == q)
        .or_else(|| {
            let mut hits = list.iter().filter(|a| {
                norm(&a.name).starts_with(&q) || id(a).starts_with(&q) || id(a).ends_with(&q)
            });
            let first = hits.next()?;
            hits.next().is_none().then_some(first)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRAVE: &str = "[Desktop Entry]\nType=Application\nName=Brave Web Browser\nName[de]=X\nExec=brave %U\nCategories=Network;WebBrowser;\nMimeType=application/pdf;text/html;x-scheme-handler/https;\n[Desktop Action new-window]\nName=New\nExec=brave --new-window\n";

    #[test]
    fn a_browser_entry_keeps_its_plain_name_and_every_claim() {
        let a = parse("brave-browser.desktop", BRAVE);
        let a = a.as_ref();
        assert_eq!(a.map(|a| a.name.as_str()), Some("Brave Web Browser"));
        assert_eq!(a.map(|a| a.browser), Some(true));
        assert_eq!(a.map(|a| a.mimes.len()), Some(3));
        assert_eq!(a.map(|a| a.claims("application/pdf")), Some(true));
    }

    #[test]
    fn a_pdf_viewer_is_not_a_browser_and_a_web_app_is_not_either() {
        let v = "[Desktop Entry]\nType=Application\nName=Reader\nExec=r %f\nMimeType=application/pdf;\n";
        assert_eq!(parse("r.desktop", v).map(|a| a.browser), Some(false));
        let w = "[Desktop Entry]\nType=Application\nName=W\nExec=chrome --app=https://x\nCategories=WebBrowser;\n";
        assert_eq!(parse("w.desktop", w).map(|a| a.browser), Some(false));
    }

    #[test]
    fn hidden_and_non_application_entries_are_skipped() {
        let h = "[Desktop Entry]\nType=Application\nName=X\nExec=x\nHidden=true\n";
        assert!(parse("h.desktop", h).is_none());
        let l = "[Desktop Entry]\nType=Link\nName=X\nExec=x\n";
        assert!(parse("l.desktop", l).is_none());
    }

    #[test]
    fn data_dirs_put_the_user_first_and_append_applications() {
        let d = data_dirs(None, Some("/a:/b"), Some("/home/u"));
        assert_eq!(
            d,
            vec![
                PathBuf::from("/home/u/.local/share/applications"),
                PathBuf::from("/a/applications"),
                PathBuf::from("/b/applications"),
            ]
        );
    }

    #[test]
    fn find_takes_an_id_a_name_or_a_unique_prefix() {
        let mk = |id: &str, name: &str| App {
            id: id.to_owned(),
            name: name.to_owned(),
            exec: "x".to_owned(),
            mimes: vec![],
            browser: false,
        };
        let l = vec![
            mk(
                "com.system76.CosmicReader.desktop",
                "COSMIC Document Reader",
            ),
            mk("com.system76.CosmicEdit.desktop", "COSMIC Text Editor"),
        ];
        assert!(find(&l, "com.system76.CosmicReader").is_some());
        assert!(find(&l, "cosmic document reader").is_some());
        assert!(
            find(&l, "cosmic").is_none(),
            "ambiguous prefix matches nothing"
        );
        assert!(find(&l, "cosmic doc").is_some());
        assert!(find(&l, "cosmic-reader").is_some());
        assert!(find(&l, "").is_none());
    }
}
