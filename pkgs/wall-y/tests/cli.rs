// SPDX-License-Identifier: GPL-3.0-or-later
//
// End-to-end checks of the `wall-y` binary: the CLI Standard surfaces (exit
// codes, envelope, structured errors, agent detection) and `set` against a
// throwaway HOME, checkout and XDG config, so no test touches the real
// desktop. GNOME (dconf) and the live session are never exercised here: every
// `set` passes `--desktop cosmic --no-apply` and runs without a display.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_wall-y");

/// A scratch HOME with a library holding one image and a checkout with a
/// lib/wallpaper.nix naming it.
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("wall-y-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let lib = root.join("home/Pictures/Wallpapers/Steelbore");
        std::fs::create_dir_all(&lib).expect("create library");
        write_png(&lib.join("first.png"), [10, 20, 30]);
        std::fs::create_dir_all(root.join("repo/lib")).expect("create repo");
        std::fs::write(
            root.join("repo/lib/wallpaper.nix"),
            "{\n  dir = \"Pictures/Wallpapers/Steelbore\";\n  name = \"first.png\";\n  file = \"${dir}/${name}\";\n}\n",
        )
        .expect("write wallpaper.nix");
        std::fs::create_dir_all(root.join("config")).expect("create config");
        Self { root }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(BIN)
            .args(args)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", self.path("home"))
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("BRAVAIS_CHECKOUT", self.path("repo"))
            .env("AI_AGENT", "wall-y-integration-test")
            .output()
            .expect("run wall-y")
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn write_png(path: &Path, rgb: [u8; 3]) {
    image::RgbImage::from_pixel(4, 3, image::Rgb(rgb))
        .save(path)
        .expect("write png");
}

fn json(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes)
        .unwrap_or_else(|e| panic!("not JSON ({e}): {}", String::from_utf8_lossy(bytes)))
}

#[test]
fn version_names_the_maintainer() {
    let out = Command::new(BIN).arg("--version").output().expect("run");
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Mohamed Hammad"), "{text}");
    assert!(text.contains("SpacecraftSoftware.org"), "{text}");
}

#[test]
fn an_agent_gets_json_and_the_agent_profile() {
    let sb = Sandbox::new("describe");
    let out = sb.run(&["describe"]);
    assert!(out.status.success());
    let v = json(&out.stdout);
    assert_eq!(v["data"]["profile"], "agent");
    assert_eq!(v["data"]["color"], false);
    assert!(
        v["metadata"]["timestamp"]
            .as_str()
            .is_some_and(|t| t.ends_with('Z'))
    );
    assert!(v["metadata"]["maintainer"].is_string());
}

#[test]
fn verbose_with_quiet_is_a_usage_error() {
    let sb = Sandbox::new("usage");
    let out = sb.run(&["list", "-v", "-q"]);
    assert_eq!(out.status.code(), Some(2));
    let v = json(&out.stderr);
    assert_eq!(v["error"]["code"], "USAGE");
    assert!(v["error"]["hint"].is_string());
}

#[test]
fn list_marks_the_configured_image_and_honours_fields() {
    let sb = Sandbox::new("list");
    let out = sb.run(&["list", "--fields", "name,configured"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = json(&out.stdout);
    assert_eq!(
        v["data"],
        serde_json::json!([{ "name": "first.png", "configured": true }])
    );
}

#[test]
fn a_missing_image_is_not_found_with_a_hint() {
    let sb = Sandbox::new("missing");
    let out = sb.run(&["set", "nope.png", "--desktop", "cosmic", "--no-apply"]);
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(json(&out.stderr)["error"]["hint"], "wall-y list");
}

#[test]
fn dry_run_changes_nothing() {
    let sb = Sandbox::new("dry");
    let src = sb.path("second.png");
    write_png(&src, [1, 2, 3]);
    let out = sb.run(&[
        "set",
        src.to_str().unwrap_or_default(),
        "--desktop",
        "cosmic",
        "--no-apply",
        "--dry-run",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = json(&out.stdout);
    assert_eq!(v["metadata"]["dry_run"], true);
    assert!(
        !sb.path("home/Pictures/Wallpapers/Steelbore/second.png")
            .exists()
    );
    let nix = std::fs::read_to_string(sb.path("repo/lib/wallpaper.nix")).unwrap_or_default();
    assert!(nix.contains("name = \"first.png\";"));
    assert!(!sb.path("config/cosmic").exists());
}

#[test]
fn set_copies_names_and_writes_cosmic() {
    let sb = Sandbox::new("set");
    let src = sb.path("second.png");
    write_png(&src, [1, 2, 3]);
    let out = sb.run(&[
        "set",
        src.to_str().unwrap_or_default(),
        "--desktop",
        "cosmic",
        "--no-apply",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = json(&out.stdout);
    assert_eq!(v["data"]["library"], "copied");
    assert_eq!(v["data"]["rebuild_needed"], true);

    let dest = sb.path("home/Pictures/Wallpapers/Steelbore/second.png");
    assert!(dest.is_file());
    let nix = std::fs::read_to_string(sb.path("repo/lib/wallpaper.nix")).unwrap_or_default();
    assert!(nix.contains("name = \"second.png\";"), "{nix}");
    let ron =
        std::fs::read_to_string(sb.path("config/cosmic/com.system76.CosmicBackground/v1/all"))
            .unwrap_or_default();
    assert!(
        ron.contains(&format!("source: Path(\"{}\")", dest.display())),
        "{ron}"
    );

    // Idempotent: the second run finds everything already in place.
    let again = sb.run(&["set", "second.png", "--desktop", "cosmic", "--no-apply"]);
    assert!(again.status.success());
    let v = json(&again.stdout);
    assert_eq!(v["data"]["library"], "already-there");
    assert_eq!(v["data"]["rebuild_needed"], false);
}

#[test]
fn a_different_image_with_the_same_name_is_a_conflict() {
    let sb = Sandbox::new("conflict");
    std::fs::create_dir_all(sb.path("elsewhere")).expect("mkdir");
    let src = sb.path("elsewhere/first.png");
    write_png(&src, [200, 100, 50]);
    let out = sb.run(&[
        "set",
        src.to_str().unwrap_or_default(),
        "--desktop",
        "cosmic",
        "--no-apply",
    ]);
    assert_eq!(out.status.code(), Some(5));
    assert_eq!(json(&out.stderr)["error"]["code"], "CONFLICT");
}

#[test]
fn dry_run_predicts_a_conflict() {
    let sb = Sandbox::new("dryconflict");
    std::fs::create_dir_all(sb.path("elsewhere")).expect("mkdir");
    let src = sb.path("elsewhere/first.png");
    write_png(&src, [200, 100, 50]);
    let out = sb.run(&[
        "set",
        src.to_str().unwrap_or_default(),
        "--desktop",
        "cosmic",
        "--no-apply",
        "--dry-run",
    ]);
    assert_eq!(out.status.code(), Some(5));
}

#[test]
fn a_missing_checkout_fails_the_set_instead_of_hiding_it() {
    let sb = Sandbox::new("norepo");
    let out = sb.run(&[
        "set",
        "first.png",
        "--desktop",
        "cosmic",
        "--no-apply",
        "--repo",
        sb.path("nowhere").to_str().unwrap_or_default(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    let v = json(&out.stdout);
    assert_eq!(v["data"]["changes"][0]["target"], "lib/wallpaper.nix");
    assert_eq!(v["data"]["changes"][0]["outcome"], "failed");
    // stderr is one JSON object per line: diagnostics, then the error.
    let last = out
        .stderr
        .split(|&b| b == b'\n')
        .rfind(|l| !l.is_empty())
        .unwrap_or_default();
    assert_eq!(json(last)["error"]["code"], "PARTIAL");
}

#[test]
fn apply_outside_a_session_is_not_found() {
    let sb = Sandbox::new("apply");
    let out = sb.run(&["apply"]);
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(json(&out.stderr)["error"]["code"], "NO_SESSION");
}

#[test]
fn schema_is_draft_2020_12() {
    let sb = Sandbox::new("schema");
    let out = sb.run(&["schema"]);
    assert!(out.status.success());
    let v = json(&out.stdout);
    assert_eq!(
        v["data"]["commands"]["apply"]["input_schema"]["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
}

// Rust guideline compliant 2026-05-18
