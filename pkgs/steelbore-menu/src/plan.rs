// SPDX-License-Identifier: GPL-3.0-or-later
//
// Which entries are duplicates of each other, and which one stays.
//
// Two different programs may share a name (GNOME's and KDE's "System
// Monitor"), so a shared name alone is reported and never acted on. Something
// else has to agree: the target, the window class, or the ID.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::entry::{Entry, Origin};
use crate::target::{self, Places, Target};

/// How sure it is that two entries of one name are the same application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Evidence {
    /// Both start the same thing.
    SameTarget,
    /// Same window class, same application part of the ID, or both web apps.
    SameApp,
    /// The other one cannot start any more.
    Broken,
    /// Nothing but the name. Left for the user to decide.
    NameOnly,
}

/// One entry that goes, or would.
#[derive(Debug, Clone, Serialize)]
pub struct Other {
    pub id: String,
    pub origin: Origin,
    pub works: bool,
    pub evidence: Evidence,
}

/// Entries of one name that some desktop shows side by side.
#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub name: String,
    pub keep: String,
    pub keep_origin: Origin,
    /// The kept entry is limited to some desktops, and hiding the others
    /// would lose the application in the rest: it is made visible everywhere.
    pub widen: bool,
    pub others: Vec<Other>,
}

impl Group {
    /// IDs that can be hidden without asking which application is which.
    pub fn certain(&self) -> impl Iterator<Item = &Other> {
        self.others
            .iter()
            .filter(|o| o.evidence != Evidence::NameOnly)
    }
}

/// The name two entries are compared by.
pub fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The desktops' own reverse-DNS prefixes. `org.gnome.Terminal` and
/// `io.elementary.terminal` end alike and are different programs.
const DESKTOP_VENDORS: [&str; 5] = [
    "org.gnome",
    "org.kde",
    "com.system76",
    "io.elementary",
    "org.xfce",
];

fn vendor(id: &str) -> Option<&'static str> {
    DESKTOP_VENDORS
        .into_iter()
        .find(|v| id.strip_prefix(v).is_some_and(|r| r.starts_with('.')))
}

/// The application part of an ID: `com.vscodium.codium.desktop` and
/// `codium.desktop` are both `codium`.
fn stem(id: &str) -> String {
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    let last = id.rsplit('.').next().unwrap_or(id).to_lowercase();
    let last = last.strip_suffix("-desktop").unwrap_or(&last);
    last.chars().filter(|c| c.is_alphanumeric()).collect()
}

fn same_app(a: &Entry, b: &Entry, places: &Places) -> Option<Evidence> {
    let (ta, tb) = (
        target::of(&a.fields.exec, places),
        target::of(&b.fields.exec, places),
    );
    if ta.is_some() && ta == tb {
        return Some(Evidence::SameTarget);
    }
    // Two sites called "Mail" are two applications.
    if let (Some(Target::WebApp(_)), Some(Target::WebApp(_))) = (&ta, &tb) {
        return None;
    }
    let class = |e: &Entry| e.fields.wm_class.as_ref().map(|c| c.to_lowercase());
    if class(a).is_some() && class(a) == class(b) {
        return Some(Evidence::SameApp);
    }
    let rivals = matches!((vendor(&a.id), vendor(&b.id)), (Some(x), Some(y)) if x != y);
    (!rivals && stem(&a.id) == stem(&b.id)).then_some(Evidence::SameApp)
}

/// What decides between duplicates, besides the entries themselves.
#[derive(Debug, Clone, Default)]
pub struct Rules {
    /// Names the user wants left alone.
    pub allowed: BTreeSet<String>,
    /// IDs that are the default handler of some file type.
    pub defaults: BTreeSet<String>,
    /// An origin to favour over the usual order.
    pub prefer: Option<Origin>,
    /// Entries the user picked by ID.
    pub picked: BTreeSet<String>,
}

const fn origin_rank(origin: Origin) -> u8 {
    match origin {
        // Declared in the configuration and updated with it.
        Origin::Nix => 4,
        Origin::Guix => 3,
        Origin::Flatpak => 2,
        Origin::Other => 1,
        // A loose file is what goes stale.
        Origin::User => 0,
    }
}

/// The groups of duplicates among the entries that are not hidden already.
pub fn groups(
    entries: &BTreeMap<String, Entry>,
    hidden: &BTreeSet<String>,
    places: &Places,
    rules: &Rules,
) -> Vec<Group> {
    let works = |e: &Entry| target::works(&e.fields.exec, e.fields.try_exec.as_deref(), places);
    let mut by_name: BTreeMap<String, Vec<&Entry>> = BTreeMap::new();
    for e in entries.values().filter(|e| !hidden.contains(&e.id)) {
        let key = name_key(&e.fields.name);
        // A missing TryExec already keeps an entry out of every menu.
        let tried = e
            .fields
            .try_exec
            .as_deref()
            .is_none_or(|t| target::works(t, None, places));
        if tried && !e.desktops().is_empty() && !rules.allowed.contains(&key) {
            by_name.entry(key).or_default().push(e);
        }
    }

    let mut out = Vec::new();
    for members in by_name.into_values() {
        let meets = |a: &Entry, b: &Entry| a.desktops().iter().any(|d| b.shown_in(d));
        let shared: Vec<&Entry> = members
            .iter()
            .filter(|a| members.iter().any(|b| a.id != b.id && meets(a, b)))
            .copied()
            .collect();
        let Some(keep) = shared.iter().copied().max_by_key(|e| {
            (
                rules.picked.contains(&e.id),
                works(e),
                rules.prefer == Some(e.origin),
                rules.defaults.contains(&e.id),
                e.desktops().len(),
                origin_rank(e.origin),
                // Last resort, so the answer never depends on scan order:
                // the shorter ID is the one without a version in it.
                std::cmp::Reverse((e.id.len(), &e.id)),
            )
        }) else {
            continue;
        };
        let others: Vec<Other> = shared
            .iter()
            .filter(|e| e.id != keep.id)
            .map(|e| {
                let alive = works(e);
                let evidence = same_app(keep, e, places).unwrap_or(if !alive && works(keep) {
                    Evidence::Broken
                } else {
                    Evidence::NameOnly
                });
                Other {
                    id: e.id.clone(),
                    origin: e.origin,
                    works: alive,
                    evidence,
                }
            })
            .collect();
        let widen = shared
            .iter()
            .filter(|e| {
                others.iter().any(|o| {
                    o.id == e.id
                        && (o.evidence != Evidence::NameOnly || rules.picked.contains(&keep.id))
                })
            })
            .any(|e| e.desktops().iter().any(|d| !keep.shown_in(d)));
        out.push(Group {
            name: keep.fields.name.clone(),
            keep: keep.id.clone(),
            keep_origin: keep.origin,
            widen,
            others,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_drop_the_vendor_and_the_desktop_suffix() {
        assert_eq!(stem("com.vscodium.codium.desktop"), stem("codium.desktop"));
        assert_eq!(
            stem("com.tutanota.Tutanota.desktop"),
            stem("tutanota-desktop.desktop")
        );
        assert_ne!(
            stem("org.gnome.SystemMonitor.desktop"),
            stem("org.kde.plasma-systemmonitor.desktop")
        );
    }

    #[test]
    fn a_vendor_is_a_whole_prefix() {
        assert_eq!(vendor("org.gnome.Terminal.desktop"), Some("org.gnome"));
        assert_eq!(vendor("org.gnomeish.Terminal.desktop"), None);
    }
}
