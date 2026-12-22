// SPDX-License-Identifier: GPL-3.0-or-later
//
// What an `Exec=` line really starts, and whether that still exists.
//
// "Same application" cannot be read off the command text: a Nix and a
// Flatpak copy, or an AppImage with and without an `env` prefix, are written
// differently. A target names the thing started instead.

use std::path::{Path, PathBuf};

/// The thing an entry starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A browser web app, by its app ID (the same in every browser profile).
    WebApp(String),
    /// A Steam game, by its app ID.
    Steam(String),
    Flatpak(String),
    /// A program and its arguments, field codes removed.
    Program(String, Vec<String>),
}

/// Where programs and Flatpak applications are looked up.
#[derive(Debug, Clone, Default)]
pub struct Places {
    pub path: Vec<PathBuf>,
    /// Flatpak installations (`/var/lib/flatpak`, `~/.local/share/flatpak`).
    pub flatpak: Vec<PathBuf>,
}

/// Split an `Exec=` value into words by the Desktop Entry quoting rules.
pub fn split_exec(exec: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let (mut have, mut quoted) = (false, false);
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                have = true;
            }
            '\\' if quoted => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            c if c.is_whitespace() && !quoted => {
                if have {
                    words.push(std::mem::take(&mut cur));
                    have = false;
                }
            }
            c => {
                cur.push(c);
                have = true;
            }
        }
    }
    if have {
        words.push(cur);
    }
    words
}

fn base(program: &str) -> &str {
    program.rsplit('/').next().unwrap_or(program)
}

/// The command words with a leading `env [-u NAME] [NAME=value…]` removed.
fn command_words(exec: &str) -> Vec<String> {
    let mut words = split_exec(exec);
    if words.first().is_some_and(|w| base(w) == "env") {
        words.remove(0);
        while let Some(w) = words.first() {
            if w == "-u" {
                words.drain(..words.len().min(2));
            } else if w.starts_with('-') || w.contains('=') {
                words.remove(0);
            } else {
                break;
            }
        }
    }
    words
}

/// The application ID of a `flatpak run` command line.
fn flatpak_id(words: &[String]) -> Option<&String> {
    if base(words.first()?) != "flatpak" || words.get(1)? != "run" {
        return None;
    }
    words.iter().skip(2).find(|w| !w.starts_with('-'))
}

/// A program as a path when it can be found, so a bare name and its full path
/// compare equal.
fn resolve(program: &str, places: &Places) -> Option<PathBuf> {
    if program.contains('/') {
        return Some(PathBuf::from(program)).filter(|p| p.exists());
    }
    places
        .path
        .iter()
        .map(|d| d.join(program))
        .find(|p| p.is_file())
}

fn canonical(path: &Path) -> String {
    std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string()
}

/// What `exec` starts, or `None` for an entry with no command.
pub fn of(exec: &str, places: &Places) -> Option<Target> {
    let words = command_words(exec);
    let program = words.first()?;
    if let Some(id) = words.iter().find_map(|w| w.strip_prefix("--app-id=")) {
        return Some(Target::WebApp(id.to_owned()));
    }
    if let Some(id) = words
        .iter()
        .find_map(|w| w.strip_prefix("steam://rungameid/"))
    {
        return Some(Target::Steam(id.to_owned()));
    }
    if let Some(id) = flatpak_id(&words) {
        return Some(Target::Flatpak(id.clone()));
    }
    let args = words
        .iter()
        .skip(1)
        // `--no-sandbox` is how AppImage tools differ from each other, not
        // part of what is started.
        .filter(|w| !(w.starts_with('%') || w.starts_with("@@") || *w == "--no-sandbox"))
        .cloned()
        .collect();
    let program = resolve(program, places).map_or_else(|| program.clone(), |p| canonical(&p));
    Some(Target::Program(program, args))
}

/// Whether the entry can still start: its program exists, and a Flatpak it
/// runs is installed. This cannot see a program that starts and then fails.
pub fn works(exec: &str, try_exec: Option<&str>, places: &Places) -> bool {
    if try_exec.is_some_and(|t| resolve(t, places).is_none()) {
        return false;
    }
    let words = command_words(exec);
    let Some(program) = words.first() else {
        return false;
    };
    match flatpak_id(&words) {
        Some(id) => places
            .flatpak
            .iter()
            .any(|root| root.join("app").join(id).exists()),
        None => resolve(program, places).is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(exec: &str) -> Option<Target> {
        of(exec, &Places::default())
    }

    #[test]
    fn an_appimage_is_the_same_with_and_without_its_wrapping() {
        assert_eq!(
            target(r#""/a/zcode.appimage" "--no-sandbox" %U"#),
            target("env DESKTOPINTEGRATION=1 /a/zcode.appimage --no-sandbox %U"),
        );
    }

    #[test]
    fn a_web_app_is_the_same_in_a_native_and_a_flatpak_browser() {
        assert_eq!(
            target("/run/current-system/sw/bin/google-chrome-stable --profile-directory=Default --app-id=epp"),
            target("/usr/bin/flatpak run --command=/app/bin/chrome com.google.Chrome --profile-directory=Default --app-id=epp"),
        );
    }

    #[test]
    fn the_flatpak_id_is_found_past_its_options() {
        assert_eq!(
            target("flatpak run --branch=stable --command=t --file-forwarding com.tutanota.Tutanota @@u %U @@"),
            Some(Target::Flatpak("com.tutanota.Tutanota".to_owned())),
        );
        assert_eq!(
            target("steam steam://rungameid/562860"),
            Some(Target::Steam("562860".to_owned())),
        );
    }

    #[test]
    fn arguments_tell_two_launchers_of_one_program_apart() {
        assert_ne!(target("office --writer %U"), target("office --calc %U"));
    }

    #[test]
    fn a_missing_program_or_flatpak_does_not_work() {
        let places = Places::default();
        assert!(!works("/nonexistent/x", None, &places));
        assert!(!works("flatpak run com.google.Chrome", None, &places));
        assert!(!works("/", Some("no-such-program"), &places));
        assert!(!works("", None, &places));
    }
}
