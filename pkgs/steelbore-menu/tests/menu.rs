// SPDX-License-Identifier: GPL-3.0-or-later
//
// The binary against a made-up home directory, with the duplicates found on
// the ThinkPad on 2026-12-22.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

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
        let root = std::env::temp_dir().join(format!("steelbore-menu-{}-{n}", std::process::id()));
        for d in [
            "home/.local/share/applications",
            "sys/share/applications",
            "bin",
        ] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        Self(root)
    }

    fn user(&self, id: &str) -> PathBuf {
        self.0.join("home/.local/share/applications").join(id)
    }

    fn system(&self, id: &str) -> PathBuf {
        self.0.join("sys/share/applications").join(id)
    }

    fn program(&self, name: &str) -> String {
        let p = self.0.join("bin").join(name);
        fs::write(&p, "").unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p.display().to_string()
    }

    fn flatpak(&self, id: &str) {
        fs::create_dir_all(self.0.join("home/.local/share/flatpak/app").join(id)).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_with(args, &[])
    }

    fn run_with(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_steelbore-menu"))
            .args(args)
            .env_clear()
            .env("HOME", self.0.join("home"))
            .env("XDG_DATA_DIRS", self.0.join("sys/share"))
            .env("PATH", self.0.join("bin"))
            .env("STEELBORE_MENU_CONFIG", self.0.join("menu.json"))
            .envs(env.iter().copied())
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&str]) -> Vec<Value> {
        let out = self.run(args);
        assert!(out.status.success(), "{args:?}: {out:?}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        v["data"].as_array().unwrap().clone()
    }

    fn role(&self, id: &str) -> Option<String> {
        self.ok(&["duplicate", "list"])
            .iter()
            .find(|r| r["id"] == id)
            .map(|r| r["role"].as_str().unwrap().to_owned())
    }
}

fn desktop(path: &Path, name: &str, exec: &str, extra: &str) {
    fs::write(
        path,
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\n{extra}"),
    )
    .unwrap();
}

/// Nix and Flatpak copies of one application.
fn ptyxis(h: &Home) {
    h.program("ptyxis");
    h.flatpak("app.devsuite.Ptyxis");
    desktop(
        &h.system("org.gnome.Ptyxis.desktop"),
        "Ptyxis",
        "ptyxis",
        "",
    );
    desktop(
        &h.system("app.devsuite.Ptyxis.desktop"),
        "Ptyxis",
        "flatpak run --command=ptyxis app.devsuite.Ptyxis",
        "",
    );
}

#[test]
fn a_read_only_duplicate_is_hidden_and_comes_back() {
    let h = Home::new();
    ptyxis(&h);
    let gone = h.role("app.devsuite.Ptyxis.desktop").is_some();
    assert!(gone);
    let before = fs::read_to_string(h.system("app.devsuite.Ptyxis.desktop")).unwrap();

    let steps = h.ok(&["duplicate", "apply", "--yes"]);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0]["action"], "hide");
    assert!(h.ok(&["duplicate", "list"]).is_empty());
    assert!(
        h.ok(&["duplicate", "apply", "--yes"]).is_empty(),
        "a second run does nothing"
    );

    let hidden = steps[0]["id"].as_str().unwrap().to_owned();
    let cover = fs::read_to_string(h.user(&hidden)).unwrap();
    assert!(cover.contains("NoDisplay=true"));

    h.ok(&["entry", "restore", &hidden]);
    assert!(!h.user(&hidden).exists());
    assert_eq!(h.ok(&["duplicate", "list"]).len(), 2);
    assert_eq!(
        fs::read_to_string(h.system("app.devsuite.Ptyxis.desktop")).unwrap(),
        before
    );
}

#[test]
fn a_dry_run_writes_nothing() {
    let h = Home::new();
    ptyxis(&h);
    let steps = h.ok(&["duplicate", "apply", "--dry-run"]);
    assert_eq!(steps[0]["applied"], false);
    assert_eq!(fs::read_dir(h.user("")).unwrap().count(), 0);
    assert!(!h.0.join("home/.local/share/steelbore-menu").exists());
}

#[test]
fn fix_needs_a_yes_when_nobody_can_answer() {
    let h = Home::new();
    ptyxis(&h);
    let out = h.run(&["duplicate", "apply"]);
    assert_eq!(out.status.code(), Some(2));
    let err: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(err["error"]["code"], "CONFIRMATION_REQUIRED");
    assert_eq!(fs::read_dir(h.user("")).unwrap().count(), 0);
}

#[test]
fn a_launcher_that_an_app_rewrites_is_backed_up_and_hidden_again() {
    let h = Home::new();
    let app = h.program("zcode.appimage");
    desktop(
        &h.user("zcode.desktop"),
        "ZCode",
        &format!("\"{app}\" \"--no-sandbox\" %U"),
        "",
    );
    let versioned = h.user("zcode.appimage_3.desktop");
    desktop(
        &versioned,
        "ZCode",
        &format!("env A=1 {app} --no-sandbox %U"),
        "Comment=mine\n",
    );
    let original = fs::read_to_string(&versioned).unwrap();

    assert_eq!(h.role("zcode.desktop").as_deref(), Some("keep"));
    h.ok(&["duplicate", "apply", "--yes"]);
    let backup =
        h.0.join("home/.local/share/steelbore-menu/backup/zcode.appimage_3.desktop");
    assert_eq!(fs::read_to_string(&backup).unwrap(), original);

    // The same launcher again needs no second backup; a changed one does.
    fs::write(&versioned, &original).unwrap();
    h.ok(&["entry", "sync"]);
    assert!(fs::read_to_string(&versioned)
        .unwrap()
        .contains("NoDisplay=true"));
    let newer = format!("{original}Keywords=new;\n");
    fs::write(&versioned, &newer).unwrap();
    h.ok(&["entry", "sync"]);
    assert_eq!(fs::read_to_string(&backup).unwrap(), original);

    h.ok(&["entry", "restore", "--all"]);
    assert_eq!(fs::read_to_string(&versioned).unwrap(), newer);
}

#[test]
fn a_left_over_web_app_loses_to_the_working_one() {
    let h = Home::new();
    let chrome = h.program("google-chrome-stable");
    desktop(
        &h.user("chrome-epp-Default.desktop"),
        "Netflix",
        &format!("{chrome} --app-id=epp"),
        "",
    );
    desktop(
        &h.user("com.google.Chrome.flextop.chrome-epp-Default.desktop"),
        "Netflix",
        "flatpak run com.google.Chrome --app-id=epp",
        "",
    );
    let r = h.ok(&["duplicate", "list"]);
    assert_eq!(r[0]["id"], "chrome-epp-Default.desktop");
    assert_eq!(r[1]["evidence"], "same-target");
    assert_eq!(r[1]["works"], false);
}

#[test]
fn two_web_apps_of_one_name_wait_for_a_choice() {
    let h = Home::new();
    let chrome = h.program("chrome");
    for id in ["aaa", "bbb"] {
        desktop(
            &h.user(&format!("chrome-{id}-Default.desktop")),
            "Mail",
            &format!("{chrome} --app-id={id}"),
            &format!("StartupWMClass=crx_{id}\n"),
        );
    }
    assert!(h.ok(&["duplicate", "apply", "--yes"]).is_empty());
    let roles = h.ok(&["duplicate", "list"]);
    assert!(roles.iter().any(|r| r["role"] == "undecided"));
}

#[test]
fn changing_ones_mind_does_not_lose_the_users_launcher() {
    let h = Home::new();
    let app = h.program("app");
    desktop(&h.system("a.desktop"), "App", &app, "");
    desktop(&h.user("b.desktop"), "App", &app, "NotShowIn=KDE;\n");
    let own = fs::read_to_string(h.user("b.desktop")).unwrap();
    for last in ["a.desktop", "b.desktop"] {
        // Hidden, then shown everywhere, then hidden again.
        for id in ["a.desktop", "b.desktop", last] {
            h.ok(&["entry", "keep", id]);
            assert_ne!(fs::read_to_string(h.user("b.desktop")).unwrap(), own);
        }
        h.ok(&["entry", "restore", "--all"]);
        assert_eq!(fs::read_to_string(h.user("b.desktop")).unwrap(), own);
        assert!(!h.user("a.desktop").exists());
    }
}

#[test]
fn different_programs_of_one_name_wait_for_a_choice() {
    let h = Home::new();
    h.program("gnome-system-monitor");
    h.program("plasma-systemmonitor");
    desktop(
        &h.system("org.gnome.SystemMonitor.desktop"),
        "System Monitor",
        "gnome-system-monitor",
        "NotShowIn=KDE;\n",
    );
    desktop(
        &h.system("org.kde.plasma-systemmonitor.desktop"),
        "System Monitor",
        "plasma-systemmonitor",
        "",
    );
    assert!(h.ok(&["duplicate", "apply", "--yes"]).is_empty());

    // Kept by hand, GNOME's must then show in Plasma too.
    let steps = h.ok(&["entry", "keep", "org.gnome.SystemMonitor"]);
    let actions: Vec<&str> = steps
        .iter()
        .map(|s| s["action"].as_str().unwrap())
        .collect();
    assert_eq!(actions, ["show", "hide"]);
    assert!(
        !fs::read_to_string(h.user("org.gnome.SystemMonitor.desktop"))
            .unwrap()
            .contains("NotShowIn")
    );
    assert!(h.ok(&["duplicate", "list"]).is_empty());

    // Changing one's mind swaps them.
    h.ok(&["entry", "keep", "org.kde.plasma-systemmonitor"]);
    let hidden = h.ok(&["entry", "list", "--hidden"]);
    assert_eq!(hidden.len(), 1);
    assert_eq!(hidden[0]["id"], "org.gnome.SystemMonitor.desktop");
    assert!(!h.user("org.kde.plasma-systemmonitor.desktop").exists());

    h.ok(&["entry", "restore", "--all"]);
    assert_eq!(
        fs::read_dir(h.user(""))
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|x| x == "desktop")
            })
            .count(),
        0
    );
}

#[test]
fn entries_no_desktop_shows_together_are_not_duplicates() {
    let h = Home::new();
    h.program("rb");
    desktop(
        &h.system("ringboard-egui.desktop"),
        "Ringboard",
        "rb",
        "NotShowIn=leftwm;\n",
    );
    desktop(
        &h.system("ringboard-egui-x11.desktop"),
        "Ringboard",
        "rb",
        "OnlyShowIn=leftwm;\n",
    );
    assert!(h.ok(&["duplicate", "list"]).is_empty());
}

#[test]
fn a_hidden_entry_returns_when_the_kept_one_is_uninstalled() {
    let h = Home::new();
    ptyxis(&h);
    h.ok(&["entry", "keep", "org.gnome.Ptyxis"]);
    let flatpak = h.user("app.devsuite.Ptyxis.desktop");
    assert!(flatpak.exists());

    let nix = h.system("org.gnome.Ptyxis.desktop");
    let text = fs::read_to_string(&nix).unwrap();
    fs::remove_file(&nix).unwrap();
    h.ok(&["entry", "sync"]);
    assert!(!flatpak.exists(), "the last copy must stay in the menu");

    fs::write(&nix, text).unwrap();
    h.ok(&["entry", "sync"]);
    assert!(flatpak.exists(), "the decision still stands");
}

#[test]
fn a_kept_entry_that_cannot_start_hides_nothing() {
    let h = Home::new();
    ptyxis(&h);
    fs::remove_file(h.0.join("bin/ptyxis")).unwrap();
    assert_eq!(
        h.run(&["entry", "keep", "org.gnome.Ptyxis"]).status.code(),
        Some(1)
    );
    assert_eq!(
        h.role("app.devsuite.Ptyxis.desktop").as_deref(),
        Some("keep")
    );
}

#[test]
fn names_can_be_left_alone_by_the_user_and_by_the_system() {
    let h = Home::new();
    ptyxis(&h);
    h.ok(&["duplicate", "allow", "ptyxis"]);
    assert!(h.ok(&["duplicate", "list"]).is_empty());
    h.ok(&["duplicate", "allow", "--remove", "Ptyxis"]);
    assert_eq!(h.ok(&["duplicate", "list"]).len(), 2);
    fs::write(h.0.join("menu.json"), r#"{"allow":["Ptyxis"]}"#).unwrap();
    assert!(h.ok(&["duplicate", "list"]).is_empty());
}

#[test]
fn a_home_manager_link_is_never_replaced() {
    let h = Home::new();
    ptyxis(&h);
    let link = h.user("app.devsuite.Ptyxis.desktop");
    symlink(h.system("app.devsuite.Ptyxis.desktop"), &link).unwrap();
    assert!(h.ok(&["entry", "hide", "app.devsuite.Ptyxis"]).is_empty());
    assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
}

#[test]
fn a_damaged_record_stops_everything() {
    let h = Home::new();
    ptyxis(&h);
    let dir = h.0.join("home/.local/share/steelbore-menu");
    fs::create_dir_all(&dir).unwrap();
    for text in [
        "{ not json",
        r#"{"hidden":{"../../x.desktop":{"name":"x"}}}"#,
        r#"{"hidden":{"x.desktop":{"name":"x","backup":"/etc/passwd"}}}"#,
    ] {
        fs::write(dir.join("menu.json"), text).unwrap();
        assert_eq!(
            h.run(&["duplicate", "apply", "--yes"]).status.code(),
            Some(5),
            "{text}"
        );
        assert_eq!(fs::read_to_string(dir.join("menu.json")).unwrap(), text);
    }
}

#[test]
fn a_default_handler_keeps_its_file_types_while_hidden() {
    let h = Home::new();
    let app = h.program("mail");
    h.program("mail2");
    desktop(
        &h.system("a.mail.desktop"),
        "Mail",
        &app,
        "MimeType=x-scheme-handler/mailto;\n",
    );
    desktop(
        &h.system("b.mail.desktop"),
        "Mail",
        "mail2",
        "MimeType=x-scheme-handler/mailto;\n",
    );
    fs::create_dir_all(h.0.join("home/.config")).unwrap();
    fs::write(
        h.0.join("home/.config/mimeapps.list"),
        "[Default Applications]\nx-scheme-handler/mailto=b.mail.desktop\n",
    )
    .unwrap();
    assert_eq!(h.role("b.mail.desktop").as_deref(), Some("keep"));
    h.ok(&["entry", "keep", "a.mail"]);
    assert!(fs::read_to_string(h.user("b.mail.desktop"))
        .unwrap()
        .contains("MimeType="));
}

/// stderr as the JSON objects it must be, one on each line.
fn lines(out: &Output) -> Vec<Value> {
    String::from_utf8(out.stderr.clone())
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{l:?}: {e}")))
        .collect()
}

fn error_of(out: &Output) -> Value {
    assert!(out.stdout.is_empty(), "an error leaves stdout empty");
    let error = lines(out).pop().unwrap()["error"].clone();
    assert_eq!(error["exit_code"], out.status.code().unwrap());
    assert!(error["hint"]
        .as_str()
        .unwrap()
        .starts_with("steelbore-menu"));
    assert!(error["timestamp"].as_str().unwrap().ends_with('Z'));
    error
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn machine_output_follows_the_cli_standard() {
    let h = Home::new();
    ptyxis(&h);
    let out = h.run(&["duplicate", "list", "--format", "jsonl", "--fields", "id"]);
    let records = text(&out.stdout);
    assert_eq!(records.lines().count(), 2);
    assert!(records.lines().all(|l| l.starts_with("{\"id\":")));

    let out = h.run(&["duplicate", "list", "--fields", "id", "--format", "csv"]);
    assert!(text(&out.stdout).starts_with("id\n"));
    assert_eq!(lines(&out)[0]["metadata"]["tool"], "steelbore-menu");

    let out = h.run(&["duplicate", "apply", "--dry-run"]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["metadata"]["dry_run"], true);
    assert_eq!(
        v["metadata"]["command"],
        "steelbore-menu duplicate apply --dry-run"
    );
}

#[test]
fn every_error_names_its_way_out() {
    let h = Home::new();
    ptyxis(&h);
    for (args, exit, code) in [
        (&["bogus"][..], 2, "INVALID_ARGUMENT"),
        (
            &["duplicate", "list", "--fields", "nope"],
            2,
            "INVALID_ARGUMENT",
        ),
        (&["duplicate", "list", "-q", "-v"], 2, "INVALID_ARGUMENT"),
        (&["entry", "hide", "a\u{1b}b"], 2, "INVALID_ARGUMENT"),
        (&["entry", "hide", "../../x"], 2, "INVALID_ARGUMENT"),
        (&["entry", "list", "--format", "mcp"], 2, "INVALID_ARGUMENT"),
        (&["entry", "keep"], 2, "MISSING_ARGUMENT"),
        (&["entry"], 2, "MISSING_ARGUMENT"),
        (&[], 2, "MISSING_ARGUMENT"),
        (&["duplicate", "apply"], 2, "CONFIRMATION_REQUIRED"),
        (&["entry", "restore", "nope"], 3, "NOT_FOUND"),
        (&["schema", "nope"], 3, "NOT_FOUND"),
    ] {
        let out = h.run(args);
        assert_eq!(out.status.code(), Some(exit), "{args:?}");
        assert_eq!(error_of(&out)["code"], code, "{args:?}");
    }
    let hint = error_of(&h.run(&["entry", "keep"]))["hint"].clone();
    assert_eq!(hint, "steelbore-menu entry keep <ID> --json");
    let too_long = "x".repeat(300);
    assert_eq!(h.run(&["entry", "hide", &too_long]).status.code(), Some(2));
}

#[test]
fn an_argument_that_is_not_text_is_an_error_and_not_a_crash() {
    use std::os::unix::ffi::OsStrExt;
    let out = Command::new(env!("CARGO_BIN_EXE_steelbore-menu"))
        .args(["entry", "hide"])
        .arg(std::ffi::OsStr::from_bytes(b"a\xff"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(error_of(&out)["code"], "INVALID_ARGUMENT");
}

#[test]
fn a_directory_that_cannot_be_used_is_a_failure() {
    let h = Home::new();
    ptyxis(&h);
    fs::write(h.0.join("home/.local/share/steelbore-menu"), "").unwrap();
    let out = h.run(&["entry", "sync"]);
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn agents_are_known_by_presence() {
    let h = Home::new();
    ptyxis(&h);
    let list = ["duplicate", "list"];
    for env in [
        ("AI_AGENT", "claude-code_2-1-218_agent"),
        ("AI_AGENT", "1"),
        ("AGENT", "x"),
    ] {
        let out = h.run_with(&list, &[env]);
        serde_json::from_slice::<Value>(&out.stdout).unwrap();
        assert!(out.stderr.is_empty(), "nothing below a warning for {env:?}");
        // Neither may an agent be trapped in the interactive view.
        let out = h.run_with(&["duplicate", "list", "-E"], &[env]);
        serde_json::from_slice::<Value>(&out.stdout).unwrap();
        let d = &lines(&out)[0]["diagnostic"];
        assert_eq!(
            (&d["severity"], &d["code"]),
            (&"warn".into(), &"TUI_FALLBACK".into())
        );
    }
}

#[test]
fn the_severity_floor_follows_the_flags() {
    let h = Home::new();
    ptyxis(&h);
    let codes = |flag: &[&str]| -> Vec<String> {
        lines(&h.run(&[&["duplicate", "list"], flag].concat()))
            .iter()
            .map(|d| d["diagnostic"]["code"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(codes(&[]), ["DUPLICATES"]);
    assert!(codes(&["--quiet"]).is_empty());
    assert_eq!(
        codes(&["--verbose"]),
        ["ACCESSIBILITY", "THEME", "DUPLICATES"]
    );
}

#[test]
fn colour_comes_from_the_theme_and_never_reaches_a_machine() {
    let h = Home::new();
    ptyxis(&h);
    let human = ["duplicate", "list", "--format", "human"];
    let truecolor = ("COLORTERM", "truecolor");
    let force = ("FORCE_COLOR", "1");
    let show = |args: &[&str], env: &[(&str, &str)]| {
        let out = h.run_with(args, env);
        text(&out.stdout) + &text(&out.stderr)
    };
    assert!(!show(&human, &[]).contains('\u{1b}'));
    assert!(!show(&human, &[("NO_COLOR", "1")]).contains('\u{1b}'));
    let modern = show(&human, &[force, truecolor]);
    // Pulse Violet, `structure` in Steelbore Modern.
    assert!(modern.contains("\u{1b}[38;2;138;108;255m"));
    assert!(modern.contains("[OK]"));
    let blue = show(
        &human,
        &[force, truecolor, ("SPACECRAFT_THEME", "steelbore-blue")],
    );
    assert_ne!(modern, blue);
    let typo = show(
        &human,
        &[force, truecolor, ("SPACECRAFT_THEME", "steelbore-bleu")],
    );
    assert_eq!(modern, typo);
    // Both set: colour stays on, in the terminal's own palette.
    let mono = show(&human, &[force, truecolor, ("NO_COLOR", "1")]);
    assert!(mono.contains('\u{1b}') && !mono.contains("38;2;"));
    assert!(!show(&["duplicate", "list", "--json"], &[force]).contains('\u{1b}'));
}

#[test]
fn accessible_mode_reads_line_by_line() {
    let h = Home::new();
    ptyxis(&h);
    let human = ["duplicate", "list", "--format", "human"];
    let table = text(&h.run(&human).stdout);
    assert!(table.starts_with("name"));
    assert!(table.contains('│'));
    let spoken = text(&h.run_with(&human, &[("SPACECRAFT_A11Y", "1")]).stdout);
    assert!(spoken.starts_with("name: Ptyxis\nrole: keep\n"));
    assert!(!spoken.contains('│'));
    let args = [&human[..], &["--no-accessible"]].concat();
    let off = h.run_with(&args, &[("SPACECRAFT_A11Y", "1")]);
    assert_eq!(text(&off.stdout), table);
    let settings = h.0.join("home/.config/steelbore");
    fs::create_dir_all(&settings).unwrap();
    fs::write(
        settings.join("menu.json"),
        r#"{"accessibility":{"enabled":true}}"#,
    )
    .unwrap();
    assert_eq!(text(&h.run(&human).stdout), spoken);
}

#[test]
fn a_damaged_settings_file_is_reported() {
    let h = Home::new();
    fs::write(h.0.join("menu.json"), "{").unwrap();
    let out = h.run(&["duplicate", "list"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(lines(&out)[0]["error"]["code"], "INVALID_CONFIG");
    assert!(h.run(&["describe"]).status.success());
}

#[test]
fn names_from_files_reach_neither_the_terminal_nor_a_hint_as_they_are() {
    let h = Home::new();
    h.program("a");
    h.program("b");
    let evil = "x'; touch pwned #.desktop";
    desktop(&h.system(evil), "Evil\u{1b}]52;c;eA==\u{7}", "a", "");
    desktop(
        &h.system("x'; touch pwned #2.desktop"),
        "Evil\u{1b}]52;c;eA==\u{7}",
        "b",
        "",
    );
    let out = h.run(&["duplicate", "list", "--format", "human"]);
    let shown = text(&out.stdout) + &text(&out.stderr);
    assert!(!shown.contains('\u{1b}') && !shown.contains('\u{7}'));
    let out = h.run(&["duplicate", "list"]);
    let hint = lines(&out)
        .iter()
        .find_map(|d| d["diagnostic"]["hint"].as_str().map(str::to_owned))
        .unwrap();
    assert!(
        hint.starts_with(r"steelbore-menu entry keep --dry-run -- 'x'\''; touch pwned #"),
        "{hint}"
    );
}

#[test]
fn names_in_any_script_survive() {
    let h = Home::new();
    h.program("a");
    let name = "سلام 你好 🦀 e\u{301}";
    desktop(&h.system("a.desktop"), name, "a", "");
    let out = h.run(&["entry", "list"]);
    assert!(!out.stdout.starts_with(&[0xEF, 0xBB, 0xBF]));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["data"][0]["name"], name);
}

#[test]
fn short_forms_work_and_are_reported_in_full() {
    let h = Home::new();
    ptyxis(&h);
    let out = h.run(&["fix", "--yes"]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        v["metadata"]["command"],
        "steelbore-menu duplicate apply --yes"
    );
    assert!(h.ok(&["duplicates"]).is_empty());
    assert_eq!(h.ok(&["undo", "--all"]).len(), 1);
}

/// Every example in the schema is run, and what it prints has the fields and
/// types the schema gives.
#[test]
fn the_examples_run_and_match_their_schema() {
    let h = Home::new();
    for (id, name) in [("codium", "VSCodium"), ("fury", "Ion Fury")] {
        let app = h.program(id);
        desktop(&h.system(&format!("{id}.desktop")), name, &app, "");
        desktop(&h.system(&format!("com.x.{id}.desktop")), name, &app, "");
    }
    let schema: Value = serde_json::from_slice(&h.run(&["schema"]).stdout).unwrap();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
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
                    let want = &fields[key];
                    let kind = match value {
                        Value::String(_) => "string",
                        Value::Bool(_) => "boolean",
                        Value::Array(_) => "array",
                        _ => "null",
                    };
                    assert_eq!(want["type"], kind, "{line}: {key}");
                    if let Some(choices) = want["enum"].as_array() {
                        assert!(choices.contains(value), "{line}: {key} = {value}");
                    }
                }
            }
        }
        let help = h.run(
            &[
                &path.split(' ').skip(1).collect::<Vec<_>>()[..],
                &["--help"],
            ]
            .concat(),
        );
        assert!(text(&help.stdout).contains("EXAMPLES:"), "{path}");
    }
    let describe: Value = serde_json::from_slice(&h.run(&["describe"]).stdout).unwrap();
    assert_eq!(
        describe["data"]["commands"].as_array().unwrap().len(),
        schema["commands"].as_array().unwrap().len()
    );
}
