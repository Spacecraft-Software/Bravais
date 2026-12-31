// SPDX-License-Identifier: GPL-3.0-or-later
//
// A rejected argument must leave the backlight alone: the exit status says
// nothing happened, and a caller may retry a relative step.
//
// Rust guideline compliant 2026-05-18

use std::fs;
use std::process::Command;

#[test]
fn an_unknown_field_changes_nothing() {
    let root = std::env::temp_dir().join(format!("steelbore-brightness-{}", std::process::id()));
    let panel = root.join("intel_backlight");
    fs::create_dir_all(&panel).expect("fake sysfs");
    fs::write(panel.join("max_brightness"), "1000").expect("max");

    for args in [
        ["set", "60"].as_slice(),
        &["set", "-10"],
        &["up"],
        &["down"],
    ] {
        fs::write(panel.join("brightness"), "500").expect("level");
        let status = Command::new(env!("CARGO_BIN_EXE_steelbore-brightness"))
            .args(args)
            .args(["--fields", "precent", "--json"])
            .env("STEELBORE_BRIGHTNESS_SYSFS", &root)
            .output()
            .expect("run")
            .status;
        assert_eq!(status.code(), Some(2), "{args:?}");
        let level = fs::read_to_string(panel.join("brightness")).expect("read");
        assert_eq!(level, "500", "{args:?} wrote before rejecting");
    }
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn a_parse_error_keeps_the_format_that_was_asked_for() {
    for args in [
        ["get", "--format", "json", "--bogus"].as_slice(),
        &["get", "--format=json", "--bogus"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_steelbore-brightness"))
            .args(args)
            .env_remove("AI_AGENT")
            .env_remove("AGENT")
            .env_remove("CI")
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(text.starts_with("{\"error\""), "{args:?}: {text}");
    }
}
