// SPDX-License-Identifier: GPL-3.0-or-later
//
// Finding the installed browsers and building the command that starts one.
//
// A browser is a desktop entry (the XDG Desktop Entry Specification) that
// carries the `WebBrowser` category or handles `x-scheme-handler/https`. The
// scan reads `$XDG_DATA_HOME/applications` and every `$XDG_DATA_DIRS`
// `applications` directory, first match winning, so it sees nixpkgs browsers,
// the BrowserOS wrapper and the Flatpak exports (Opera) alike, and a browser
// installed later appears with no rebuild of this tool.
//
// Standard §3.1: no `unwrap`/`expect` on a runtime path; no `unsafe`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// One installed browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Browser {
    /// Desktop file id, e.g. `google-chrome.desktop`.
    pub id: String,
    pub name: String,
    /// The `Exec=` line as written.
    pub exec: String,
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

/// Every browser found under `dirs`, sorted by name (case-insensitive).
pub fn scan(dirs: &[PathBuf]) -> Vec<Browser> {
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
            // A shadowed id stays shadowed even when the winner is not a
            // browser: the spec's precedence is per id, not per kind.
            if !seen.insert(id.clone()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if let Some(b) = parse_browser(&id, &text) {
                found.push(b);
            }
        }
    }
    found.sort_by_key(|b| b.name.to_lowercase());
    found
}

/// `Some` when `text` is a visible, non-terminal application entry that is a
/// browser. Chrome web apps (`--app=`) are not.
pub fn parse_browser(id: &str, text: &str) -> Option<Browser> {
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
            "NoDisplay" | "Hidden" | "Terminal" if v.trim() == "true" => hidden = true,
            _ => {}
        }
    }
    let exec = exec?;
    let is_browser = categories.split(';').any(|c| c == "WebBrowser")
        || mime.split(';').any(|m| m == "x-scheme-handler/https");
    if hidden || kind.as_deref() != Some("Application") || !is_browser || exec.contains("--app=") {
        return None;
    }
    Some(Browser {
        id: id.to_owned(),
        name: name.unwrap_or_else(|| id.trim_end_matches(".desktop").to_owned()),
        exec,
    })
}

/// Split an `Exec=` value into words by the Desktop Entry quoting rules
/// (double quotes group; backslash escapes inside them).
pub fn split_exec(exec: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut have = false;
    let mut quoted = false;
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
                    have = true;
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

/// The argv that starts `exec` with `urls`: field codes expand to the URLs
/// (`%u`/`%f` take the first, `%U`/`%F` all of them) or vanish, `%%` is a
/// literal percent, and Flatpak's `@@u … @@` file-forwarding markers drop.
pub fn build_argv(exec: &str, urls: &[String]) -> Vec<String> {
    let mut argv = Vec::new();
    for word in split_exec(exec) {
        match word.as_str() {
            "@@" | "@@u" | "@@f" | "@@F" => {}
            "%U" | "%F" => argv.extend(urls.iter().cloned()),
            "%u" | "%f" => argv.extend(urls.first().cloned()),
            w if w.len() == 2 && w.starts_with('%') && "ikcdDnNvm".contains(&w[1..]) => {}
            w => argv.push(w.replace("%%", "%")),
        }
    }
    argv
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHROME: &str = "[Desktop Entry]\nType=Application\nName=Google Chrome\nName[de]=X\nExec=/nix/store/a/bin/google-chrome-stable %U\nCategories=Network;WebBrowser;\nMimeType=x-scheme-handler/https;\n[Desktop Action new-window]\nName=New Window\nExec=chrome --new-window\n";

    #[test]
    fn a_web_browser_entry_is_found_with_its_plain_name() {
        let b = parse_browser("google-chrome.desktop", CHROME);
        assert_eq!(
            b,
            Some(Browser {
                id: "google-chrome.desktop".to_owned(),
                name: "Google Chrome".to_owned(),
                exec: "/nix/store/a/bin/google-chrome-stable %U".to_owned(),
            })
        );
    }

    #[test]
    fn a_handler_of_https_counts_without_the_category() {
        let t = "[Desktop Entry]\nType=Application\nName=Odd\nExec=odd %u\nMimeType=x-scheme-handler/https;\n";
        assert!(parse_browser("odd.desktop", t).is_some());
    }

    #[test]
    fn hidden_terminal_and_web_app_entries_are_not_browsers() {
        let base = "[Desktop Entry]\nType=Application\nName=X\nCategories=WebBrowser;\n";
        assert!(parse_browser("a.desktop", &format!("{base}Exec=x\nNoDisplay=true\n")).is_none());
        assert!(parse_browser("a.desktop", &format!("{base}Exec=x\nTerminal=true\n")).is_none());
        assert!(
            parse_browser("a.desktop", &format!("{base}Exec=chrome --app=https://x\n")).is_none()
        );
        assert!(parse_browser(
            "a.desktop",
            "[Desktop Entry]\nType=Application\nName=Y\nExec=y\n"
        )
        .is_none());
    }

    #[test]
    fn exec_splitting_honours_quotes() {
        assert_eq!(
            split_exec(r#""/opt/My Browser/b" --flag "a \"q\"" %U"#),
            vec!["/opt/My Browser/b", "--flag", "a \"q\"", "%U"]
        );
    }

    #[test]
    fn field_codes_expand_or_vanish() {
        let urls = vec!["https://a".to_owned(), "https://b".to_owned()];
        assert_eq!(
            build_argv("b %U", &urls),
            vec!["b", "https://a", "https://b"]
        );
        assert_eq!(build_argv("b %u", &urls), vec!["b", "https://a"]);
        assert_eq!(build_argv("b %U", &[]), vec!["b"]);
        assert_eq!(build_argv("b %i %c %k 100%%", &[]), vec!["b", "100%"]);
    }

    #[test]
    fn flatpak_file_forwarding_markers_drop() {
        assert_eq!(
            build_argv(
                "/usr/bin/flatpak run --command=opera com.opera.Opera @@u %U @@",
                &[]
            ),
            vec![
                "/usr/bin/flatpak",
                "run",
                "--command=opera",
                "com.opera.Opera"
            ]
        );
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
    fn the_first_directory_wins_per_id() {
        let tmp = std::env::temp_dir().join(format!("stb-browser-{}", std::process::id()));
        let (a, b) = (tmp.join("a"), tmp.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(
            a.join("x.desktop"),
            "[Desktop Entry]\nType=Application\nName=First\nExec=f\nCategories=WebBrowser;\n",
        )
        .unwrap();
        std::fs::write(
            b.join("x.desktop"),
            "[Desktop Entry]\nType=Application\nName=Second\nExec=s\nCategories=WebBrowser;\n",
        )
        .unwrap();
        std::fs::write(
            b.join("y.desktop"),
            "[Desktop Entry]\nType=Application\nName=Alpha\nExec=y\nCategories=WebBrowser;\n",
        )
        .unwrap();
        let got = scan(&[a, b]);
        let _ = std::fs::remove_dir_all(&tmp);
        let names: Vec<_> = got.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "First"]);
    }
}
