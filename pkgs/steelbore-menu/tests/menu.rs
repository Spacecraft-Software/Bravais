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
        Command::new(env!("CARGO_BIN_EXE_steelbore-menu"))
            .args(args)
            .env_clear()
            .env("HOME", self.0.join("home"))
            .env("XDG_DATA_DIRS", self.0.join("sys/share"))
            .env("PATH", self.0.join("bin"))
            .env("STEELBORE_MENU_CONFIG", self.0.join("menu.json"))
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
        self.ok(&["duplicates"])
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

    let steps = h.ok(&["fix", "--yes"]);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0]["action"], "hide");
    assert!(h.ok(&["duplicates"]).is_empty());
    assert!(
        h.ok(&["fix", "--yes"]).is_empty(),
        "a second run does nothing"
    );

    let hidden = steps[0]["id"].as_str().unwrap().to_owned();
    let cover = fs::read_to_string(h.user(&hidden)).unwrap();
    assert!(cover.contains("NoDisplay=true"));

    h.ok(&["undo", &hidden]);
    assert!(!h.user(&hidden).exists());
    assert_eq!(h.ok(&["duplicates"]).len(), 2);
    assert_eq!(
        fs::read_to_string(h.system("app.devsuite.Ptyxis.desktop")).unwrap(),
        before
    );
}

#[test]
fn a_dry_run_writes_nothing() {
    let h = Home::new();
    ptyxis(&h);
    let steps = h.ok(&["fix", "--dry-run"]);
    assert_eq!(steps[0]["applied"], false);
    assert_eq!(fs::read_dir(h.user("")).unwrap().count(), 0);
    assert!(!h.0.join("home/.local/share/steelbore-menu").exists());
}

#[test]
fn fix_needs_a_yes_when_nobody_can_answer() {
    let h = Home::new();
    ptyxis(&h);
    let out = h.run(&["fix"]);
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
    h.ok(&["fix", "--yes"]);
    let backup =
        h.0.join("home/.local/share/steelbore-menu/backup/zcode.appimage_3.desktop");
    assert_eq!(fs::read_to_string(&backup).unwrap(), original);

    // The same launcher again needs no second backup; a changed one does.
    fs::write(&versioned, &original).unwrap();
    h.ok(&["refresh"]);
    assert!(fs::read_to_string(&versioned)
        .unwrap()
        .contains("NoDisplay=true"));
    let newer = format!("{original}Keywords=new;\n");
    fs::write(&versioned, &newer).unwrap();
    h.ok(&["refresh"]);
    assert_eq!(fs::read_to_string(&backup).unwrap(), original);

    h.ok(&["undo", "--all"]);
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
    let r = h.ok(&["duplicates"]);
    assert_eq!(r[0]["id"], "chrome-epp-Default.desktop");
    assert_eq!(r[1]["evidence"], "same-target");
    assert_eq!(r[1]["works"], false);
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
    assert!(h.ok(&["fix", "--yes"]).is_empty());

    // Kept by hand, GNOME's must then show in Plasma too.
    let steps = h.ok(&["keep", "org.gnome.SystemMonitor"]);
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
    assert!(h.ok(&["duplicates"]).is_empty());

    // Changing one's mind swaps them.
    h.ok(&["keep", "org.kde.plasma-systemmonitor"]);
    let hidden = h.ok(&["list", "--hidden"]);
    assert_eq!(hidden.len(), 1);
    assert_eq!(hidden[0]["id"], "org.gnome.SystemMonitor.desktop");
    assert!(!h.user("org.kde.plasma-systemmonitor.desktop").exists());

    h.ok(&["undo", "--all"]);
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
    assert!(h.ok(&["duplicates"]).is_empty());
}

#[test]
fn a_hidden_entry_returns_when_the_kept_one_is_uninstalled() {
    let h = Home::new();
    ptyxis(&h);
    h.ok(&["keep", "org.gnome.Ptyxis"]);
    let flatpak = h.user("app.devsuite.Ptyxis.desktop");
    assert!(flatpak.exists());

    let nix = h.system("org.gnome.Ptyxis.desktop");
    let text = fs::read_to_string(&nix).unwrap();
    fs::remove_file(&nix).unwrap();
    h.ok(&["refresh"]);
    assert!(!flatpak.exists(), "the last copy must stay in the menu");

    fs::write(&nix, text).unwrap();
    h.ok(&["refresh"]);
    assert!(flatpak.exists(), "the decision still stands");
}

#[test]
fn a_kept_entry_that_cannot_start_hides_nothing() {
    let h = Home::new();
    ptyxis(&h);
    fs::remove_file(h.0.join("bin/ptyxis")).unwrap();
    assert_eq!(h.run(&["keep", "org.gnome.Ptyxis"]).status.code(), Some(1));
    assert_eq!(
        h.role("app.devsuite.Ptyxis.desktop").as_deref(),
        Some("keep")
    );
}

#[test]
fn names_can_be_left_alone_by_the_user_and_by_the_system() {
    let h = Home::new();
    ptyxis(&h);
    h.ok(&["allow", "ptyxis"]);
    assert!(h.ok(&["duplicates"]).is_empty());
    h.ok(&["allow", "--remove", "Ptyxis"]);
    assert_eq!(h.ok(&["duplicates"]).len(), 2);
    fs::write(h.0.join("menu.json"), r#"{"allow":["Ptyxis"]}"#).unwrap();
    assert!(h.ok(&["duplicates"]).is_empty());
}

#[test]
fn a_home_manager_link_is_never_replaced() {
    let h = Home::new();
    ptyxis(&h);
    let link = h.user("app.devsuite.Ptyxis.desktop");
    symlink(h.system("app.devsuite.Ptyxis.desktop"), &link).unwrap();
    assert!(h.ok(&["hide", "app.devsuite.Ptyxis"]).is_empty());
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
        assert_eq!(h.run(&["fix", "--yes"]).status.code(), Some(5), "{text}");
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
    h.ok(&["keep", "a.mail"]);
    assert!(fs::read_to_string(h.user("b.mail.desktop"))
        .unwrap()
        .contains("MimeType="));
}

#[test]
fn machine_output_follows_the_cli_standard() {
    let h = Home::new();
    ptyxis(&h);
    let out = h.run(&["duplicates", "--format", "jsonl", "--fields", "id"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.lines().count(), 2);
    assert!(text.lines().all(|l| l.starts_with("{\"id\":")));
    assert_eq!(
        h.run(&["duplicates", "--fields", "nope"]).status.code(),
        Some(2)
    );
    assert_eq!(h.run(&["bogus"]).status.code(), Some(2));
    assert_eq!(h.run(&["undo", "nope"]).status.code(), Some(3));
}
