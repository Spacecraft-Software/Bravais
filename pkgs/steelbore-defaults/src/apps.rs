// SPDX-License-Identifier: GPL-3.0-or-later
//
// The installed applications and the types each one claims (`MimeType=`).
//
// `$XDG_DATA_HOME/applications` beats every `$XDG_DATA_DIRS` directory for the
// same desktop file ID, so an entry that `steelbore-menu` hid, and whose copy
// claims nothing, claims nothing here either.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use crate::mime::Database;

/// `applications` may hold subdirectories (`kde/foo.desktop` is
/// `kde-foo.desktop`). Nothing real nests deeper; the bound stops a symlink
/// loop.
const MAX_DEPTH: usize = 4;

/// Longest accepted ID: a file name's limit.
const MAX_ID: usize = 255;

const WEB: [&str; 2] = ["x-scheme-handler/http", "x-scheme-handler/https"];

/// One installed application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    pub name: String,
    /// Canonical names of the claimed types.
    pub types: BTreeSet<String>,
}

impl App {
    /// It opens web links.
    pub fn is_browser(&self) -> bool {
        WEB.iter().any(|t| self.types.contains(*t))
    }
}

/// Applications by desktop file ID.
pub type Apps = BTreeMap<String, App>;

/// A desktop file ID that is safe in a file name and in a `mimeapps.list`,
/// where `;` separates IDs.
pub fn valid_id(id: &str) -> bool {
    id.len() > ".desktop".len()
        && id.len() <= MAX_ID
        && id.ends_with(".desktop")
        && !id.starts_with('.')
        && !id.contains(['/', ';'])
        && !id.chars().any(char::is_control)
}

/// `None` for anything that is not an application, or that says it is deleted.
/// `NoDisplay` entries stay: they are the ones made only to open files.
fn parse(text: &str, db: &Database) -> Option<App> {
    let mut in_main = false;
    let (mut kind, mut name, mut exec, mut types) = ("", "", "", "");
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        let (true, Some((key, value))) = (in_main, line.split_once('=')) else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Type" => kind = value,
            "Name" => name = value,
            "Exec" => exec = value,
            "MimeType" => types = value,
            "Hidden" if value == "true" => return None,
            _ => {}
        }
    }
    if kind != "Application" || name.is_empty() || exec.is_empty() {
        return None;
    }
    Some(App {
        name: name.to_owned(),
        types: types
            .split(';')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| db.canonical(t))
            .collect(),
    })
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

/// Every application under `dirs`, highest precedence first.
pub fn scan(dirs: &[PathBuf], db: &Database) -> Apps {
    let mut found = Apps::new();
    let mut decided = HashSet::new();
    let mut seen_dirs = HashSet::new();
    for dir in dirs {
        // XDG_DATA_DIRS repeats directories, some through links.
        if !seen_dirs.insert(std::fs::canonicalize(dir).unwrap_or_else(|_| dir.clone())) {
            continue;
        }
        let mut files = Vec::new();
        collect(dir, "", 0, &mut files);
        for (id, path) in files {
            // Not UTF-8, or a dangling link: no desktop reads it either.
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            // The first file decides, also when it says the entry is gone.
            if decided.insert(id.clone()) {
                if let Some(app) = parse(&text, db) {
                    found.insert(id, app);
                }
            }
        }
    }
    found
}

/// The IDs that claim `kind`, in the order COSMIC Files offers them: by name.
/// It opens the first when no default is set (`mime_app.rs`, `reload`).
pub fn claimants<'a>(apps: &'a Apps, kind: &str) -> Vec<&'a str> {
    let mut out: Vec<(String, &str)> = apps
        .iter()
        .filter(|(_, a)| a.types.contains(kind))
        .map(|(id, a)| (a.name.to_lowercase(), id.as_str()))
        .collect();
    out.sort();
    out.into_iter().map(|(_, id)| id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRAVE: &str = "[Desktop Entry]\nType=Application\nName=Brave\nExec=brave\nMimeType=application/pdf; x-scheme-handler/https;\n[Desktop Action x]\nName=New\nMimeType=a/b;\n";

    #[test]
    fn only_the_main_group_is_read() {
        let a = parse(BRAVE, &Database::default()).unwrap();
        assert_eq!(a.name, "Brave");
        assert!(a.is_browser() && a.types.contains("application/pdf"));
        assert!(!a.types.contains("a/b"));
    }

    #[test]
    fn deleted_and_incomplete_entries_are_no_applications() {
        let db = Database::default();
        assert!(parse(&BRAVE.replace("Exec=brave", "Hidden=true"), &db).is_none());
        assert!(parse(&BRAVE.replace("Exec=brave", ""), &db).is_none());
        assert!(parse(&BRAVE.replace("Application", "Link"), &db).is_none());
    }

    #[test]
    fn an_id_is_one_item_of_a_list() {
        assert!(valid_id("Ion Fury.desktop"));
        for bad in [
            "a;b.desktop",
            "../x.desktop",
            ".desktop",
            "x",
            "a\n.desktop",
        ] {
            assert!(!valid_id(bad), "{bad:?}");
        }
    }
}
