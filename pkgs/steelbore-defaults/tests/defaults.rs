// SPDX-License-Identifier: GPL-3.0-or-later
//
// The binary against a made-up home directory, with the PDF handlers found on
// the ThinkPad on 2026-12-22, when COSMIC Files opened a PDF in Brave.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

const SESSIONS: [&str; 8] = [
    "cosmic",
    "gnome",
    "kde",
    "leftwm",
    "mango",
    "margo",
    "margo:mango",
    "niri",
];

struct Home(PathBuf);

static NEXT: AtomicU32 = AtomicU32::new(0);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Home {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("steelbore-defaults-{}-{n}", std::process::id()));
        for d in ["home/.config/steelbore", "sys/applications", "sys/mime"] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        let h = Self(root);
        let web = "x-scheme-handler/http;x-scheme-handler/https;text/html;";
        h.app(
            "brave-browser",
            "Brave",
            &format!("application/pdf;application/rss+xml;{web}"),
        );
        h.app(
            "com.brave.Browser",
            "Brave",
            &format!("application/pdf;{web}"),
        );
        h.app("browseros", "BrowserOS", web);
        h.app("firefox", "Firefox", web);
        h.app("pdfcraft", "PdfCraft", "application/pdf;");
        h.app("okular", "Okular", "application/x-pdf;");
        h.app("reader", "COSMIC Reader", "application/pdf;");
        h.app("tuta", "Tuta Mail", "x-scheme-handler/mailto;");
        fs::write(
            h.0.join("sys/mime/aliases"),
            "application/x-pdf application/pdf\n",
        )
        .unwrap();
        fs::write(
            h.0.join("sys/mime/globs2"),
            "# x\n50:application/pdf:*.pdf\n",
        )
        .unwrap();
        h.system("reader", "browseros");
        h
    }

    fn app(&self, id: &str, name: &str, types: &str) {
        fs::write(
            self.0
                .join("sys/applications")
                .join(format!("{id}.desktop")),
            format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec={id}\nMimeType={types}\n"
            ),
        )
        .unwrap();
    }

    /// What a rebuild installs: the registry and Home Manager's list.
    fn system(&self, pdf: &str, browser: &str) {
        let registry = format!(
            r#"{{"roles":{{
                "pdfViewer":{{"desktopId":"{pdf}.desktop","mimeTypes":["application/pdf"]}},
                "browser":{{"desktopId":"{browser}.desktop","mimeTypes":["text/html","x-scheme-handler/http","x-scheme-handler/https"]}},
                "termEditor":{{"desktopId":"","mimeTypes":[]}}}},
              "catalog":{{"brave":{{"role":"browser","desktopId":"brave-browser.desktop","mimeTypes":["text/html","x-scheme-handler/http","x-scheme-handler/https"]}}}}}}"#
        );
        fs::write(self.config("steelbore/default-apps.json"), registry).unwrap();
        fs::write(
            self.config("mimeapps.list"),
            format!("[Default Applications]\napplication/pdf={pdf}.desktop\ntext/html={browser}.desktop\nx-scheme-handler/http={browser}.desktop\nx-scheme-handler/https={browser}.desktop\n"),
        )
        .unwrap();
    }

    /// The state the PDF was opened in: nothing declared for PDF files.
    fn undeclared(&self) {
        fs::write(self.config("steelbore/default-apps.json"), "{}").unwrap();
        fs::remove_file(self.config("mimeapps.list")).unwrap();
    }

    fn config(&self, name: &str) -> PathBuf {
        self.0.join("home/.config").join(name)
    }

    fn session(&self, name: &str) -> PathBuf {
        self.config(&format!("{name}-mimeapps.list"))
    }

    fn run_with(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_steelbore-defaults"))
            .args(args)
            .env_clear()
            .env("HOME", self.0.join("home"))
            .env("XDG_DATA_DIRS", self.0.join("sys"))
            .env("XDG_CONFIG_DIRS", self.0.join("etc"))
            .env("XDG_CURRENT_DESKTOP", "COSMIC")
            .envs(env.iter().copied())
            .output()
            .unwrap()
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_with(args, &[])
    }

    fn ok(&self, args: &[&str]) -> Vec<Value> {
        let out = self.run(args);
        assert!(out.status.success(), "{args:?}: {out:?}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        v["data"].as_array().unwrap().clone()
    }

    fn opens(&self, kind: &str) -> String {
        self.ok(&["type", "list"])
            .iter()
            .find(|r| r["type"] == kind)
            .map(|r| r["opens"].as_str().unwrap().to_owned())
            .unwrap()
    }
}

fn lines(out: &Output) -> Vec<Value> {
    String::from_utf8(out.stderr.clone())
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{l:?}: {e}")))
        .collect()
}

fn codes(out: &Output) -> Vec<String> {
    lines(out)
        .iter()
        .filter_map(|l| l["diagnostic"]["code"].as_str().map(str::to_owned))
        .collect()
}

fn error_of(out: &Output) -> Value {
    assert!(out.stdout.is_empty(), "an error leaves stdout empty");
    let error = lines(out).pop().unwrap()["error"].clone();
    assert_eq!(error["exit_code"], out.status.code().unwrap());
    assert!(!error["hint"].as_str().unwrap().is_empty());
    assert!(error["timestamp"].as_str().unwrap().ends_with('Z'));
    error
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

const PDF: &str = "application/pdf";

#[test]
fn an_undeclared_pdf_opens_in_brave_and_the_audit_says_so() {
    let h = Home::new();
    h.undeclared();
    assert_eq!(h.opens(PDF), "brave-browser.desktop");
    let out = h.run(&["audit"]);
    assert!(codes(&out).contains(&"UNSET".to_owned()));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let pdf = v["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["type"] == PDF)
        .unwrap();
    assert_eq!(pdf["state"], "unset");
    assert_eq!(pdf["browsers"].as_array().unwrap().len(), 2);
    assert!(pdf.get("default").is_none(), "nulls are left out");
}

#[test]
fn a_choice_counts_in_every_session_and_can_be_taken_back() {
    let h = Home::new();
    assert_eq!(h.opens(PDF), "reader.desktop");
    let steps = h.ok(&["type", "set", ".pdf", "okular"]);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0]["was"], "reader.desktop");
    for s in SESSIONS {
        assert!(fs::read_to_string(h.session(s))
            .unwrap()
            .contains("application/pdf=okular.desktop"));
    }
    assert_eq!(h.opens(PDF), "okular.desktop");
    assert!(
        h.ok(&["type", "set", PDF, "Okular"]).is_empty(),
        "a second run does nothing"
    );
    assert_eq!(h.ok(&["type", "reset", ".pdf"]).len(), 1);
    assert_eq!(h.opens(PDF), "reader.desktop");
    for s in SESSIONS {
        assert!(!h.session(s).exists());
    }
    assert!(h.ok(&["type", "reset", ".pdf"]).is_empty());
}

#[test]
fn a_role_sets_all_of_its_types() {
    let h = Home::new();
    assert_eq!(h.ok(&["type", "set", "browser", "firefox"]).len(), 3);
    assert_eq!(h.opens("x-scheme-handler/https"), "firefox.desktop");
    // The slug of the registry, although two applications are named Brave.
    assert_eq!(h.ok(&["set", "browser", "brave"]).len(), 3);
    assert_eq!(h.opens("text/html"), "brave-browser.desktop");
    // The declared one needs no record.
    h.ok(&["type", "set", "browser", "browseros"]);
    assert!(!h.session("cosmic").exists());
    assert_eq!(h.opens("text/html"), "browseros.desktop");
}

#[test]
fn the_right_file_is_read_for_a_compound_desktop() {
    let h = Home::new();
    fs::write(
        h.session("mango"),
        "[Default Applications]\napplication/pdf=okular.desktop;\n",
    )
    .unwrap();
    let out = h.run_with(
        &["type", "get", ".pdf"],
        &[("XDG_CURRENT_DESKTOP", "margo:mango")],
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["data"][0]["id"], "okular.desktop");
    assert_eq!(h.ok(&["type", "get", ".pdf"])[0]["id"], "reader.desktop");
}

#[test]
fn a_dry_run_writes_nothing() {
    let h = Home::new();
    let steps = h.ok(&["type", "set", ".pdf", "okular", "--dry-run"]);
    assert_eq!(steps[0]["applied"], false);
    assert!(!h.session("cosmic").exists());
    assert!(!h.0.join("home/.local").exists());
}

#[test]
fn a_choice_made_in_cosmic_files_survives_and_can_be_reset() {
    let h = Home::new();
    h.ok(&["type", "set", ".pdf", "okular"]);
    // COSMIC Files rewrites the file without comments.
    fs::write(
        h.session("cosmic"),
        "[Default Applications]\napplication/pdf=pdfcraft.desktop\nx-scheme-handler/mailto=tuta.desktop\n",
    )
    .unwrap();
    assert_eq!(h.opens(PDF), "pdfcraft.desktop");
    // The system now declares another reader, so our choice is over; the one
    // made in COSMIC is not ours to drop.
    h.system("brave-browser", "browseros");
    assert_eq!(h.ok(&["type", "sync"]).len(), 1);
    assert_eq!(h.opens(PDF), "pdfcraft.desktop");
    assert!(!h.session("niri").exists());
    h.ok(&["type", "reset", ".pdf"]);
    assert_eq!(h.opens(PDF), "brave-browser.desktop");
    assert!(fs::read_to_string(h.session("cosmic"))
        .unwrap()
        .contains("mailto=tuta.desktop"));
}

#[test]
fn a_rebuild_keeps_choices_and_drops_temporary_ones() {
    let h = Home::new();
    h.ok(&["type", "set", ".pdf", "okular"]);
    h.ok(&["type", "set", "browser", "firefox", "--temporary"]);
    let gone = h.ok(&["type", "sync"]);
    assert_eq!(gone.len(), 3);
    assert_eq!(h.opens("text/html"), "browseros.desktop");
    assert_eq!(h.opens(PDF), "okular.desktop");
    assert!(h.ok(&["type", "sync"]).is_empty());

    h.ok(&["type", "set", "browser", "firefox", "--temporary"]);
    assert_eq!(h.ok(&["type", "reset", "--all", "--temporary"]).len(), 3);
    assert_eq!(h.opens(PDF), "okular.desktop");
    assert_eq!(h.ok(&["type", "reset", "--all"]).len(), 1);
}

#[test]
fn an_uninstalled_default_is_reported_and_passed_over() {
    let h = Home::new();
    fs::remove_file(h.0.join("sys/applications/reader.desktop")).unwrap();
    let r = h.ok(&["type", "list", "--role", "pdfViewer"]);
    assert_eq!(r[0]["state"], "missing");
    assert_eq!(r[0]["opens"], "brave-browser.desktop");
}

#[test]
fn a_home_manager_link_is_never_replaced() {
    let h = Home::new();
    let target = h.0.join("store-file");
    fs::write(&target, "[Default Applications]\n").unwrap();
    symlink(&target, h.session("niri")).unwrap();
    let out = h.run(&["type", "set", ".pdf", "okular"]);
    assert!(codes(&out).contains(&"LEFT_ALONE".to_owned()));
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        "[Default Applications]\n"
    );
}

#[test]
fn a_damaged_record_stops_everything() {
    let h = Home::new();
    h.ok(&["type", "set", ".pdf", "okular"]);
    let file =
        h.0.join("home/.local/share/steelbore-defaults/choices.json");
    for bad in ["{", r#"{"types":{"a/b\nc":{"app":"x.desktop"}}}"#] {
        fs::write(&file, bad).unwrap();
        let out = h.run(&["type", "reset", "--all"]);
        assert_eq!(out.status.code(), Some(5));
        assert_eq!(error_of(&out)["code"], "DAMAGED_RECORD");
    }
}

#[test]
fn an_application_that_claims_nothing_of_it_is_set_with_a_warning() {
    let h = Home::new();
    let out = h.run(&["type", "set", "mailto:", "firefox"]);
    assert!(out.status.success());
    assert_eq!(codes(&out), ["CHANGED", "NOT_CLAIMED"]);
    assert_eq!(h.opens("x-scheme-handler/mailto"), "firefox.desktop");
}

#[test]
fn every_error_names_its_way_out() {
    let h = Home::new();
    for (args, exit, code) in [
        (&["bogus"][..], 2, "INVALID_ARGUMENT"),
        (&["type", "list", "--fields", "nope"], 2, "INVALID_ARGUMENT"),
        (
            &["type", "set", ".pdf", "okular", "--fields", "nope"],
            2,
            "INVALID_ARGUMENT",
        ),
        (&["type", "list", "-q", "-v"], 2, "INVALID_ARGUMENT"),
        (
            &["type", "set", "a/b\u{1b}", "okular"],
            2,
            "INVALID_ARGUMENT",
        ),
        (&["type", "set", "a/b=c", "okular"], 2, "INVALID_ARGUMENT"),
        (&["type", "set", "1x:", "okular"], 2, "INVALID_ARGUMENT"),
        (&["type", "set", "termEditor", "okular"], 2, "NO_TYPES"),
        (&["type", "list", "--format", "mcp"], 2, "INVALID_ARGUMENT"),
        (&["type", "set", ".pdf"], 2, "MISSING_ARGUMENT"),
        (&["type"], 2, "MISSING_ARGUMENT"),
        (&[], 2, "MISSING_ARGUMENT"),
        (&["type", "reset"], 2, "MISSING_ARGUMENT"),
        (&["type", "set", ".pdf", "nope"], 3, "NOT_FOUND"),
        (&["type", "set", ".nope", "okular"], 3, "NOT_FOUND"),
        (&["type", "get", "nope"], 3, "NOT_FOUND"),
        (&["schema", "nope"], 3, "NOT_FOUND"),
        (&["type", "set", ".pdf", "BRAVE!"], 3, "NOT_FOUND"),
    ] {
        let out = h.run(args);
        assert_eq!(out.status.code(), Some(exit), "{args:?}");
        assert_eq!(error_of(&out)["code"], code, "{args:?}");
    }
    assert!(!h.session("cosmic").exists());
    fs::write(h.config("steelbore/default-apps.json"), "{}").unwrap();
    let out = h.run(&["type", "set", ".pdf", "brave"]);
    assert_eq!(error_of(&out)["code"], "AMBIGUOUS");
    fs::write(h.config("steelbore/default-apps.json"), "{").unwrap();
    assert_eq!(
        error_of(&h.run(&["type", "list"]))["code"],
        "INVALID_CONFIG"
    );
}

#[test]
fn agents_are_known_by_presence() {
    let h = Home::new();
    for env in [("AI_AGENT", "claude-code_2-1-218_agent"), ("AGENT", "x")] {
        let out = h.run_with(&["type", "set", ".pdf", "okular"], &[env]);
        serde_json::from_slice::<Value>(&out.stdout).unwrap();
        assert!(out.stderr.is_empty(), "nothing below a warning for {env:?}");
        let out = h.run_with(&["app", "list", "-E"], &[env]);
        assert_eq!(codes(&out), ["TUI_FALLBACK"]);
    }
}

#[test]
fn names_from_files_do_not_reach_the_terminal_as_they_are() {
    let h = Home::new();
    h.app(
        "evil",
        "E\u{1b}]52;c;eA==\u{7}",
        "application/pdf;x/\u{1b}[31m;",
    );
    for args in [
        &["app", "list"][..],
        &["type", "list"],
        &["type", "get", ".pdf"],
    ] {
        let out = h.run(&[args, &["--format", "human"]].concat());
        let shown = text(&out.stdout) + &text(&out.stderr);
        assert!(!shown.contains('\u{1b}') && !shown.contains('\u{7}'));
    }
}

#[test]
fn accessible_mode_reads_line_by_line() {
    let h = Home::new();
    let args = ["type", "get", ".pdf", "--format", "human"];
    assert!(text(&h.run(&args).stdout).contains('│'));
    let spoken = text(&h.run_with(&args, &[("SPACECRAFT_A11Y", "1")]).stdout);
    assert!(spoken.starts_with("name: COSMIC Reader\ndefault: yes\n"));
}

/// Every example in the schema is run, and what it prints has the fields and
/// types the schema gives.
#[test]
fn the_examples_run_and_match_their_schema() {
    let h = Home::new();
    let schema: Value = serde_json::from_slice(&h.run(&["schema"]).stdout).unwrap();
    for command in schema["commands"].as_array().unwrap() {
        let path = command["command"].as_str().unwrap();
        for example in command["examples"].as_array().unwrap() {
            let line = example["command"].as_str().unwrap();
            assert!(line.starts_with(path), "{line}");
            let args: Vec<&str> = line.split(' ').skip(1).collect();
            let out = h.run(&args);
            assert_eq!(out.status.code(), Some(0), "{line}: {out:?}");
            let v: Value = serde_json::from_slice(&out.stdout).unwrap();
            let data = &command["output_schema"]["properties"]["data"];
            let Some(fields) = data["items"]["properties"].as_object() else {
                continue;
            };
            for record in v["data"].as_array().unwrap() {
                for (key, value) in record.as_object().unwrap() {
                    let kind = match value {
                        Value::String(_) => "string",
                        Value::Bool(_) => "boolean",
                        Value::Array(_) => "array",
                        _ => "null",
                    };
                    assert_eq!(fields[key]["type"], kind, "{line}: {key}");
                }
            }
        }
        let words: Vec<_> = path.split(' ').skip(1).chain(["--help"]).collect();
        assert!(text(&h.run(&words).stdout).contains("EXAMPLES:"), "{path}");
    }
}
