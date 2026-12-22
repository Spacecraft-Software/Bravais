// SPDX-License-Identifier: GPL-3.0-or-later
//
// The choices, and the files that make them count.
//
// `mimeapps.list` belongs to Home Manager and is read-only, but every desktop
// reads `<desktop>-mimeapps.list` beside it first. A choice is one line in that
// file for each session, plus a record of what the system said at the time.
//
// Safety: only `$XDG_CONFIG_HOME/<desktop>-mimeapps.list` and this tool's own
// directory are written. COSMIC Files rewrites the same file when a default is
// chosen in its "Open with" window, so nothing assumes the file is ours alone:
// a change replaces the lines of the types it is about and leaves every other
// line as it is. A file is removed only when this tool made it and no entry is
// left. Writes go to a temporary file that is renamed into place.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::apps;
use crate::mime::{self, Database};

/// First line of a file this tool made.
pub const MARK: &str = "# steelbore-defaults: change these with `steelbore-defaults type set`";

const GROUP: &str = "[Default Applications]";

/// Every session this system can start, as in lib/default-apps.nix. The names
/// are those of [`mime::desktop_names`].
pub const DESKTOPS: [&str; 8] = [
    "cosmic",
    "gnome",
    "kde",
    "leftwm",
    "mango",
    "margo",
    "margo:mango",
    "niri",
];

/// One choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub app: String,
    /// What the registry declared for the type when the choice was made. A
    /// later, different declaration is the newer decision and replaces it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Dropped by the next `type sync`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub temporary: bool,
}

/// The record file: choices by type.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub types: BTreeMap<String, Choice>,
}

/// What to do with the line of one type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    Set(String),
    /// Remove it, whoever wrote it.
    Clear,
    /// Remove it only if it still names this application.
    Drop(String),
}

#[derive(Debug, Clone)]
pub struct Store {
    /// `$XDG_CONFIG_HOME`
    config: PathBuf,
    /// `$XDG_DATA_HOME/steelbore-defaults`
    dir: PathBuf,
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Put the path in the message: an error about "a file" cannot be acted on.
fn about(path: &Path) -> impl Fn(io::Error) -> io::Error + '_ {
    move |e| io::Error::new(e.kind(), format!("`{}`: {e}", path.display()))
}

fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = std::ffi::OsString::from(".");
    tmp.push(name);
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = path.with_file_name(tmp);
    let result = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// `text` with the edits made in its `[Default Applications]` group, or `None`
/// when a file of ours has nothing left in it.
fn edited(text: &str, edits: &BTreeMap<String, Edit>, db: &Database) -> Option<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut group_at = None;
    let mut inside = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inside = trimmed == GROUP;
            if inside && group_at.is_none() {
                group_at = Some(lines.len());
            }
        } else if let (true, Some((kind, ids))) = (inside, trimmed.split_once('=')) {
            // A line under another name of the type would win over ours.
            let gone = match edits.get(&db.canonical(kind.trim())) {
                None => false,
                Some(Edit::Set(_) | Edit::Clear) => true,
                Some(Edit::Drop(app)) => ids.trim().trim_end_matches(';') == app,
            };
            if gone {
                continue;
            }
        }
        lines.push(line.to_owned());
    }
    let added: Vec<String> = edits
        .iter()
        .filter_map(|(kind, e)| match e {
            Edit::Set(app) => Some(format!("{kind}={app}")),
            Edit::Clear | Edit::Drop(_) => None,
        })
        .collect();
    if !added.is_empty() {
        let at = group_at.unwrap_or_else(|| {
            lines.push(GROUP.to_owned());
            lines.len() - 1
        });
        lines.splice(at + 1..=at, added);
    }
    let ours = lines.first().is_some_and(|l| l == MARK);
    let empty = !lines
        .iter()
        .any(|l| !l.trim_start().starts_with('#') && l.contains('='));
    (!(ours && empty)).then(|| lines.join("\n") + "\n")
}

impl Store {
    pub fn new(config: &Path, data: &Path) -> Self {
        Self {
            config: config.to_path_buf(),
            dir: data.join("steelbore-defaults"),
        }
    }

    pub fn record(&self) -> PathBuf {
        self.dir.join("choices.json")
    }

    /// Hold off a second run (a rebuild and a command at once). The lock ends
    /// with the returned file.
    pub fn lock(&self) -> io::Result<File> {
        std::fs::create_dir_all(&self.dir).map_err(about(&self.dir))?;
        let path = self.dir.join("lock");
        let f = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(about(&path))?;
        f.lock()?;
        Ok(f)
    }

    /// The record; empty when there is none. A damaged one is an error, never
    /// a fresh start: the choices in it would stay in the files for good.
    pub fn load(&self) -> io::Result<State> {
        let path = self.record();
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(State::default()),
            Err(e) => return Err(about(&path)(e)),
        };
        let state: State = serde_json::from_str(&text)
            .map_err(|e| invalid(format!("`{}`: {e}", path.display())))?;
        for (kind, choice) in &state.types {
            if !mime::valid_type(kind) || !apps::valid_id(&choice.app) {
                return Err(invalid(format!("`{}`: bad entry {kind:?}", path.display())));
            }
        }
        Ok(state)
    }

    fn save(&self, state: &State) -> io::Result<()> {
        let path = self.record();
        let text = serde_json::to_string_pretty(state).map_err(io::Error::from)?;
        write_atomic(&path, &format!("{text}\n")).map_err(about(&path))
    }

    /// Record `state`, then edit the file of every session, and of `running`
    /// when it is another one. Returns the files left alone: a link there is
    /// Home Manager's, and replacing it would make the next activation fail.
    pub fn apply(
        &self,
        state: &State,
        edits: &BTreeMap<String, Edit>,
        running: &[String],
        db: &Database,
    ) -> io::Result<Vec<PathBuf>> {
        self.save(state)?;
        let names: BTreeSet<&str> = DESKTOPS
            .into_iter()
            .chain(running.iter().map(String::as_str))
            .collect();
        let mut skipped = Vec::new();
        for name in names {
            let path = self.config.join(mime::list_name(name));
            if path.is_symlink() {
                skipped.push(path);
                continue;
            }
            let old = match std::fs::read_to_string(&path) {
                Ok(t) => Some(t),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(about(&path)(e)),
            };
            let fresh = format!("{MARK}\n{GROUP}\n");
            match edited(old.as_deref().unwrap_or(&fresh), edits, db) {
                Some(new) if old.as_ref() != Some(&new) => {
                    write_atomic(&path, &new).map_err(about(&path))?;
                }
                None if old.is_some() => std::fs::remove_file(&path).map_err(about(&path))?,
                _ => {}
            }
        }
        Ok(skipped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(kind: &str, e: Edit) -> BTreeMap<String, Edit> {
        BTreeMap::from([(kind.to_owned(), e)])
    }

    fn edit(text: &str, e: Edit) -> Option<String> {
        edited(text, &one("a/b", e), &Database::default())
    }

    #[test]
    fn other_lines_survive_an_edit() {
        let theirs = "[Added Associations]\na/b=k.desktop\n[Default Applications]\na/b=x.desktop;\na/c=y.desktop\n";
        let new = edit(theirs, Edit::Set("z.desktop".into())).unwrap();
        assert_eq!(
            new,
            "[Added Associations]\na/b=k.desktop\n[Default Applications]\na/b=z.desktop\na/c=y.desktop\n"
        );
        assert_eq!(edit(&new, Edit::Set("z.desktop".into())).unwrap(), new);
        // Somebody chose another one since: leave it.
        assert_eq!(
            edit(theirs, Edit::Drop("z.desktop".into())).unwrap(),
            theirs
        );
        assert!(!edit(theirs, Edit::Drop("x.desktop".into()))
            .unwrap()
            .contains("a/b=x"));
    }

    #[test]
    fn a_missing_group_is_added() {
        let new = edit(
            "[Added Associations]\na/b=k\n",
            Edit::Set("z.desktop".into()),
        )
        .unwrap();
        assert!(new.ends_with("[Default Applications]\na/b=z.desktop\n"));
        assert_eq!(
            edit("", Edit::Set("z.desktop".into())).unwrap(),
            "[Default Applications]\na/b=z.desktop\n"
        );
    }

    #[test]
    fn only_our_own_empty_file_goes() {
        let ours = format!("{MARK}\n{GROUP}\na/b=x.desktop\n");
        assert_eq!(edit(&ours, Edit::Clear), None);
        assert!(edit("[Default Applications]\na/b=x.desktop\n", Edit::Clear).is_some());
    }

    #[test]
    fn overflow_checks_are_on() {
        // Standard §3.2.2: this fails in a build that lost its checks.
        let wrapped =
            std::panic::catch_unwind(|| std::hint::black_box(u8::MAX) + std::hint::black_box(1u8));
        assert!(wrapped.is_err(), "overflow checks are off in this build");
    }
}
