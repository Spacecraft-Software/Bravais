// SPDX-License-Identifier: GPL-3.0-or-later
//
// The user's decisions, and making the menu match them.
//
// `menu.json` records what is hidden and why; `reconcile` compares that with
// the files on disk and returns the steps that are missing. Every command that
// changes something edits the record and reconciles, so running it twice, or
// after an application rewrote its own launcher, ends in the same place.
//
// Safety: nothing outside `$XDG_DATA_HOME` is written. A file of the user's is
// copied to the backup directory before anything is written over it, and no
// backup is ever deleted or overwritten. Writes go to a temporary file that is
// renamed into place, so an interrupted run leaves the old file or the new
// one. An entry is hidden only while the one kept instead of it still works.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::entry::{self, Cover, Entry};
use crate::target::{self, Places};

/// One hidden entry.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hidden {
    pub name: String,
    /// The entry kept instead. Without one it was hidden for its own sake.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<String>,
    /// The user's original file, when this entry was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup: Option<PathBuf>,
}

/// An entry made visible in every desktop.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup: Option<PathBuf>,
}

/// The record file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub hidden: BTreeMap<String, Hidden>,
    pub shown: BTreeMap<String, Shown>,
    /// Lower-cased names whose duplicates the user wants to keep.
    pub allowed: BTreeSet<String>,
    /// Names already announced by `entry sync --notify`.
    pub notified: BTreeSet<String>,
}

impl State {
    pub fn backups(&self) -> BTreeMap<String, PathBuf> {
        let hidden = self
            .hidden
            .iter()
            .filter_map(|(id, h)| Some((id.clone(), h.backup.clone()?)));
        let shown = self
            .shown
            .iter()
            .filter_map(|(id, s)| Some((id.clone(), s.backup.clone()?)));
        hidden.chain(shown).collect()
    }

    /// Take over the backups `before` knows of for entries still covered here.
    /// An entry that goes from hidden to shown, or back, gets a new record,
    /// and its cover is the only file left in place of the user's.
    pub fn inherit_backups(&mut self, before: &Self) {
        let known = self.backups();
        for (id, path) in before.backups() {
            if !known.contains_key(&id) {
                self.set_backup(&id, Some(path));
            }
        }
    }

    fn set_backup(&mut self, id: &str, path: Option<PathBuf>) {
        if let Some(h) = self.hidden.get_mut(id) {
            h.backup = path;
        } else if let Some(s) = self.shown.get_mut(id) {
            s.backup = path;
        }
    }
}

/// The directories this tool writes.
#[derive(Debug, Clone)]
pub struct Store {
    /// `$XDG_DATA_HOME/applications`
    pub apps: PathBuf,
    /// `$XDG_DATA_HOME/steelbore-menu`
    pub dir: PathBuf,
}

/// One change to a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum Step {
    /// Copy the user's file aside, before the step that writes over it.
    Backup {
        id: String,
        from: PathBuf,
        to: PathBuf,
    },
    /// Cover the entry so that no menu shows it.
    Hide {
        id: String,
        path: PathBuf,
        #[serde(skip)]
        text: String,
    },
    /// Cover the entry so that every desktop's menu shows it.
    Show {
        id: String,
        path: PathBuf,
        #[serde(skip)]
        text: String,
    },
    /// Put the user's file back.
    Restore {
        id: String,
        from: PathBuf,
        to: PathBuf,
    },
    /// Remove a covering file this tool wrote.
    Uncover { id: String, path: PathBuf },
}

/// What `reconcile` found.
#[derive(Debug, Default)]
pub struct Steps {
    pub steps: Vec<Step>,
    pub warnings: Vec<String>,
}

fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no parent directory"))?;
    std::fs::create_dir_all(dir)?;
    // Not `*.desktop`, so no menu ever reads a half-written file.
    let tmp = dir.join(format!(".steelbore-menu-{}.tmp", std::process::id()));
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

impl Store {
    pub fn new(data_home: &Path) -> Self {
        Self {
            apps: data_home.join("applications"),
            dir: data_home.join("steelbore-menu"),
        }
    }

    fn record(&self) -> PathBuf {
        self.dir.join("menu.json")
    }

    /// Hold off a second run (the login service and a command at once). The
    /// lock ends with the returned file.
    pub fn lock(&self) -> io::Result<File> {
        std::fs::create_dir_all(&self.dir)?;
        let f = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join("lock"))?;
        f.lock()?;
        Ok(f)
    }

    /// The record; empty when there is none. A damaged one is an error, never
    /// a fresh start: it knows where the user's own files are.
    pub fn load(&self) -> io::Result<State> {
        let text = match std::fs::read_to_string(self.record()) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(State::default()),
            Err(e) => return Err(e),
        };
        let state: State = serde_json::from_str(&text).map_err(io::Error::from)?;
        let bad_id = state
            .hidden
            .keys()
            .chain(state.shown.keys())
            .find(|id| !entry::valid_id(id));
        let backup_dir = self.dir.join("backup");
        let bad_backup = state
            .backups()
            .into_values()
            .find(|p| p.parent() != Some(backup_dir.as_path()));
        match (bad_id, bad_backup) {
            (Some(id), _) => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid entry ID {id:?}"),
            )),
            (_, Some(p)) => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("backup outside {}: {}", backup_dir.display(), p.display()),
            )),
            _ => Ok(state),
        }
    }

    pub fn save(&self, state: &State) -> io::Result<()> {
        let text = serde_json::to_string_pretty(state).map_err(io::Error::from)?;
        write_atomic(&self.record(), &format!("{text}\n"))
    }

    /// A backup path for `text`: an existing backup with the same content, or
    /// the first free name.
    fn backup_path(&self, id: &str, text: &str) -> PathBuf {
        let dir = self.dir.join("backup");
        let mut n = 0u32;
        loop {
            let name = if n == 0 {
                id.to_owned()
            } else {
                format!("{id}.{n}")
            };
            let path = dir.join(name);
            match std::fs::read_to_string(&path) {
                Ok(old) if old == text => return path,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return path,
                _ => n = n.saturating_add(1),
            }
        }
    }

    /// The steps that take one entry to `cover`, or back to its own state.
    fn steps_for(
        &self,
        id: &str,
        cover: Option<Cover>,
        backup: Option<&PathBuf>,
        entries: &BTreeMap<String, Entry>,
        out: &mut Steps,
    ) {
        let path = self.apps.join(id);
        let on_disk = std::fs::read_to_string(&path).ok();
        let ours = on_disk
            .as_deref()
            .is_some_and(|t| entry::parse(t).mark.is_some());
        let id = id.to_owned();
        // Uninstalled: nothing to cover, so a leftover cover goes too.
        let source = entries.get(&id);
        let (Some(cover), Some(source)) = (cover, source) else {
            if ours {
                out.steps.push(match backup {
                    Some(from) if from.exists() => Step::Restore {
                        id,
                        from: from.clone(),
                        to: path,
                    },
                    _ => Step::Uncover { id, path },
                });
            }
            return;
        };
        if entry::is_link(&path) {
            out.warnings.push(format!(
                "`{id}` is a link that Home Manager owns; change it in the configuration"
            ));
            return;
        }
        let text = entry::render(&source.text, cover);
        if on_disk.as_deref() == Some(text.as_str()) {
            return;
        }
        if let Some(own) = on_disk.filter(|_| !ours) {
            out.steps.push(Step::Backup {
                id: id.clone(),
                from: path.clone(),
                to: self.backup_path(&id, &own),
            });
        } else if !ours && path.symlink_metadata().is_ok() {
            // Something is there and it is not readable text.
            out.warnings
                .push(format!("`{id}` cannot be read; left alone"));
            return;
        }
        out.steps.push(match cover {
            Cover::Hidden { .. } => Step::Hide { id, path, text },
            Cover::Shown => Step::Show { id, path, text },
        });
    }

    /// The steps that make the files match `state`. `before` is the record as
    /// it was loaded: what it covers and `state` no longer does is uncovered.
    pub fn reconcile(
        &self,
        before: &State,
        state: &State,
        entries: &BTreeMap<String, Entry>,
        places: &Places,
        defaults: &BTreeSet<String>,
    ) -> Steps {
        let works = |e: &Entry| target::works(&e.fields.exec, e.fields.try_exec.as_deref(), places);
        let mut out = Steps::default();
        let backups: BTreeMap<_, _> = before
            .backups()
            .into_iter()
            .chain(state.backups())
            .collect();
        let ids: BTreeSet<&String> = before
            .hidden
            .keys()
            .chain(before.shown.keys())
            .chain(state.hidden.keys())
            .chain(state.shown.keys())
            .collect();
        for id in ids {
            let cover = if let Some(h) = state.hidden.get(id) {
                let kept = h.keep.as_ref().is_none_or(|k| {
                    !state.hidden.contains_key(k)
                        && entries.get(k).is_some_and(|e| {
                            works(e) && (state.shown.contains_key(k) || !e.desktops().is_empty())
                        })
                });
                if !kept && entries.contains_key(id) {
                    out.warnings.push(format!(
                        "`{id}` is visible again: `{}`, kept instead of it, no longer works",
                        h.keep.as_deref().unwrap_or_default()
                    ));
                }
                kept.then(|| Cover::Hidden {
                    keep_mime: defaults.contains(id) && entries.get(id).is_some_and(works),
                })
            } else {
                state.shown.contains_key(id).then_some(Cover::Shown)
            };
            self.steps_for(id, cover, backups.get(id), entries, &mut out);
        }
        out
    }

    /// Carry out `steps` and save `state`. Backups are made and recorded
    /// first, so the record never lags behind a file that was written over.
    pub fn apply(&self, state: &mut State, steps: &[Step]) -> io::Result<()> {
        for step in steps {
            if let Step::Backup { id, from, to } = step {
                if !to.exists() {
                    write_atomic(to, &std::fs::read_to_string(from)?)?;
                }
                state.set_backup(id, Some(to.clone()));
            }
        }
        self.save(state)?;
        for step in steps {
            match step {
                Step::Backup { .. } => {}
                Step::Hide { path, text, .. } | Step::Show { path, text, .. } => {
                    write_atomic(path, text)?;
                }
                Step::Restore { id, from, to } => {
                    // A copy, not a move: the backup stays.
                    write_atomic(to, &std::fs::read_to_string(from)?)?;
                    state.set_backup(id, None);
                }
                Step::Uncover { path, .. } => std::fs::remove_file(path)?,
            }
        }
        self.save(state)
    }
}
