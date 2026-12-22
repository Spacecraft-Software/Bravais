// SPDX-License-Identifier: GPL-3.0-or-later
//
// Type names, and which application the `mimeapps.list` files name for one.
//
// The files are read in the order of the MIME Applications specification: for
// each directory first `<desktop>-mimeapps.list`, then `mimeapps.list`. The
// first installed application named for a type is its default.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Longest accepted type name (RFC 6838 allows 127 on each side of the slash).
const MAX_TYPE: usize = 255;

/// What the shared MIME database says about names.
#[derive(Debug, Clone, Default)]
pub struct Database {
    aliases: BTreeMap<String, String>,
    /// Extension, lower case and without its dot, to type and weight.
    extensions: BTreeMap<String, (u32, String)>,
}

impl Database {
    /// Read `mime/aliases` and `mime/globs2` below each data directory. A
    /// file that is missing adds nothing.
    pub fn load(data_dirs: &[PathBuf]) -> Self {
        let mut db = Self::default();
        let read = |d: &Path, name: &str| {
            std::fs::read_to_string(d.join("mime").join(name)).unwrap_or_default()
        };
        for dir in data_dirs {
            db.add_aliases(&read(dir, "aliases"));
            db.add_globs(&read(dir, "globs2"));
        }
        db
    }

    fn add_aliases(&mut self, text: &str) {
        for (alias, name) in text.lines().filter_map(|l| l.split_once(' ')) {
            self.aliases
                .entry(alias.to_owned())
                .or_insert_with(|| name.trim().to_owned());
        }
    }

    /// `50:application/pdf:*.pdf`, possibly with flags after another colon.
    fn add_globs(&mut self, text: &str) {
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let mut parts = line.split(':');
            let (Some(weight), Some(kind), Some(glob)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let (Ok(weight), Some(ext)) = (weight.parse::<u32>(), glob.strip_prefix("*.")) else {
                continue;
            };
            if ext.contains(['*', '?', '[']) {
                continue;
            }
            let new = (weight, kind.to_owned());
            // The heavier rule wins; between equals, the earlier directory.
            self.extensions
                .entry(ext.to_lowercase())
                .and_modify(|old| {
                    if new.0 > old.0 {
                        old.clone_from(&new);
                    }
                })
                .or_insert_with(|| new.clone());
        }
    }

    /// The name desktops look a type up by.
    pub fn canonical(&self, kind: &str) -> String {
        let kind = kind.to_lowercase();
        self.aliases.get(&kind).cloned().unwrap_or(kind)
    }

    /// The type of files named `*.ext`.
    pub fn of_extension(&self, ext: &str) -> Option<&str> {
        self.extensions
            .get(&ext.to_lowercase())
            .map(|(_, t)| t.as_str())
    }
}

/// A type name that is safe as a key of a `mimeapps.list`.
pub fn valid_type(kind: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || "!#$&^_.+-".contains(c))
    };
    kind.len() <= MAX_TYPE
        && !kind.starts_with('#')
        && kind
            .split_once('/')
            .is_some_and(|(a, b)| part(a) && part(b))
}

/// The type that stands for links of a scheme: `mailto` or `https`.
pub fn of_scheme(scheme: &str) -> Option<String> {
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    valid.then(|| format!("x-scheme-handler/{}", scheme.to_lowercase()))
}

/// What the first file that names an application for a type says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub app: String,
    pub source: PathBuf,
}

/// The `[Default Applications]` of every file, in reading order.
#[derive(Debug, Clone, Default)]
pub struct Defaults(BTreeMap<String, Vec<Named>>);

/// The lines of `[Default Applications]`: type and IDs.
pub fn entries(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut inside = false;
    text.lines().map(str::trim).filter_map(move |line| {
        if line.starts_with('[') {
            inside = line == "[Default Applications]";
            return None;
        }
        let (kind, ids) = line.split_once('=').filter(|_| inside)?;
        (!kind.starts_with('#')).then(|| (kind.trim(), ids.trim()))
    })
}

impl Defaults {
    pub fn load(files: &[PathBuf], db: &Database) -> Self {
        let mut out = Self::default();
        for file in files {
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            for (kind, ids) in entries(&text) {
                let list = out.0.entry(db.canonical(kind)).or_default();
                list.extend(
                    ids.split(';')
                        .map(str::trim)
                        .filter(|id| !id.is_empty())
                        .map(|id| Named {
                            app: id.to_owned(),
                            source: file.clone(),
                        }),
                );
            }
        }
        out
    }

    /// The default for `kind`, and whether it is installed. When none of the
    /// named applications is, the first one named is returned.
    pub fn of(&self, kind: &str, installed: impl Fn(&str) -> bool) -> Option<(&Named, bool)> {
        let named = self.0.get(kind)?;
        named
            .iter()
            .find(|n| installed(&n.app))
            .map(|n| (n, true))
            .or_else(|| named.first().map(|n| (n, false)))
    }

    pub fn types(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }
}

/// The names `<desktop>-mimeapps.list` files may have for a value of
/// `$XDG_CURRENT_DESKTOP`. `GLib` looks for one file per colon-separated part;
/// COSMIC Files, which also runs in the other sessions, for the whole value.
pub fn desktop_names(current: &str) -> Vec<String> {
    let whole = current.to_ascii_lowercase();
    let mut out: Vec<String> = Vec::new();
    for name in whole.split(':').chain([whole.as_str()]) {
        if !name.is_empty() && !name.contains('/') && !out.iter().any(|o| o == name) {
            out.push(name.to_owned());
        }
    }
    out
}

/// Every list file, in reading order, whether or not it exists.
pub fn list_files(dirs: &[PathBuf], desktops: &[String]) -> Vec<PathBuf> {
    dirs.iter()
        .flat_map(|d| {
            desktops
                .iter()
                .map(|n| d.join(list_name(n)))
                .chain([d.join("mimeapps.list")])
        })
        .collect()
}

pub fn list_name(desktop: &str) -> String {
    format!("{desktop}-mimeapps.list")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_follow_the_weights() {
        let mut db = Database::default();
        db.add_globs("# c\n50:application/pdf:*.pdf\n40:a/low:*.pdf\n50:a/v:*,v\n60:a/x:*.PDF\n50:text/x-c:*.c:cs\n");
        assert_eq!(db.of_extension("Pdf"), Some("a/x"));
        assert_eq!(db.of_extension("c"), Some("text/x-c"));
        assert_eq!(db.of_extension("v"), None);
    }

    #[test]
    fn aliases_lead_to_one_name() {
        let mut db = Database::default();
        db.add_aliases("application/x-pdf application/pdf\n");
        assert_eq!(db.canonical("Application/X-PDF"), "application/pdf");
        assert_eq!(db.canonical("a/b"), "a/b");
    }

    #[test]
    fn a_type_cannot_add_a_line_or_a_group() {
        assert!(valid_type("x-scheme-handler/web+ap") && valid_type("image/svg+xml"));
        for bad in [
            "pdf", "a/", "/b", "a/b=c", "a/b\nc/d", "[a/b]", "a/b/c", "#a/b", "a/b c",
        ] {
            assert!(!valid_type(bad), "{bad:?}");
        }
        assert_eq!(
            of_scheme("MailTo").as_deref(),
            Some("x-scheme-handler/mailto")
        );
        assert_eq!(of_scheme("1a"), None);
    }

    #[test]
    fn only_the_defaults_group_counts() {
        let text =
            "a/z=0\n[Added Associations]\na/b=x;\n[Default Applications]\n#a/c=y\na/d = p;q;\n";
        assert_eq!(entries(text).collect::<Vec<_>>(), [("a/d", "p;q;")]);
    }

    #[test]
    fn a_compound_desktop_has_three_files() {
        assert_eq!(
            desktop_names("margo:mango"),
            ["margo", "mango", "margo:mango"]
        );
        assert_eq!(desktop_names("COSMIC"), ["cosmic"]);
        assert!(desktop_names("../x").is_empty() && desktop_names("").is_empty());
    }
}
