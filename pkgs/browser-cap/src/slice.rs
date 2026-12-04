// SPDX-License-Identifier: GPL-3.0-or-later
//
// The browsers' slice, as the user's systemd manager sees it.
//
// modules/core/memory.nix writes `app-browsers.slice` (MemoryHigh, MemoryMax,
// MemorySwapMax) and moves every Flatpak browser's scope into it. Lifting the
// cap is `systemctl --user set-property --runtime … =infinity`, which writes
// one drop-in per property, `50-<Property>.conf`, under
// $XDG_RUNTIME_DIR/systemd/user.control/app-browsers.slice.d/. Restoring it
// removes those three files and reloads the manager, nothing else: `systemctl
// --user revert` would also delete any drop-in of the user's own in
// ~/.config/systemd/user/app-browsers.slice.d/. The state is read through
// `systemctl show`: the manager owns it, and the cgroup files would miss a
// limit set but not yet applied.

use std::process::Command;

use serde::Serialize;

/// The unit memory.nix configures.
pub const SLICE: &str = "app-browsers.slice";

/// The three limits the cap consists of, in the order `systemctl` is given them.
pub const LIMITS: [&str; 3] = ["MemoryHigh", "MemoryMax", "MemorySwapMax"];

/// The directory `set-property` writes this slice's overrides into, under
/// either control root (runtime or persistent).
const CONTROL_DIR: &str = "/systemd/user.control/app-browsers.slice.d/";

/// What `browser-cap status` reports (and `on`/`off` after acting).
#[derive(Debug, Serialize)]
pub struct Status {
    /// `capped`, `lifted`, or `not-configured` (no unit file: not Bravais, or
    /// not rebuilt since the cap was added).
    pub state: State,
    pub unit: &'static str,
    /// The limits in force now, in bytes; `null` is no limit.
    pub limits: Limits,
    /// The limits Bravais configured, as written in the unit (`50%`, …); what
    /// `browser-cap on` returns to. `null` when the unit has no file.
    pub configured: Option<Configured>,
    /// What the browsers use now, in bytes; `null` while none is running.
    pub memory_current: Option<u64>,
    pub swap_current: Option<u64>,
    /// Where the override that lifts the cap lives, when there is one.
    pub override_paths: Vec<String>,
    /// `true` when the override survives a logout (a `set-property` without
    /// `--runtime`, made by hand); `browser-cap on` removes it all the same.
    pub override_persistent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Capped,
    Lifted,
    NotConfigured,
}

impl State {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Capped => "capped",
            Self::Lifted => "lifted",
            Self::NotConfigured => "not-configured",
        }
    }
}

#[derive(Debug, Serialize)]
#[expect(
    clippy::struct_field_names,
    reason = "the names are systemd's MemoryHigh, MemoryMax and MemorySwapMax, which are the JSON keys too"
)]
pub struct Limits {
    pub memory_high: Option<u64>,
    pub memory_max: Option<u64>,
    pub memory_swap_max: Option<u64>,
}

#[derive(Debug, Default, Serialize)]
#[expect(
    clippy::struct_field_names,
    reason = "the names are systemd's MemoryHigh, MemoryMax and MemorySwapMax, which are the JSON keys too"
)]
pub struct Configured {
    pub memory_high: Option<String>,
    pub memory_max: Option<String>,
    pub memory_swap_max: Option<String>,
}

/// Why a `systemctl` call did not give an answer.
#[derive(Debug)]
pub enum Error {
    /// `systemctl` could not be started at all.
    Spawn(std::io::Error),
    /// It ran and failed; the text is its stderr (or stdout when that is empty).
    Failed(String),
    /// An override file could not be removed.
    Remove(String, std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn(e) => write!(f, "cannot run systemctl: {e}"),
            Self::Failed(msg) => write!(f, "systemctl failed: {msg}"),
            Self::Remove(path, e) => write!(f, "cannot remove {path}: {e}"),
        }
    }
}

/// The argv of `browser-cap off`.
pub fn lift_argv() -> Vec<String> {
    let mut argv = vec![
        "systemctl".to_owned(),
        "--user".to_owned(),
        "set-property".to_owned(),
        "--runtime".to_owned(),
        SLICE.to_owned(),
    ];
    argv.extend(LIMITS.iter().map(|l| format!("{l}=infinity")));
    argv
}

/// The reload `browser-cap on` runs after removing the overrides.
pub fn reload_argv() -> Vec<String> {
    ["systemctl", "--user", "daemon-reload"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

/// Whether a drop-in is one `browser-cap off` writes: a memory limit set by
/// `set-property` on this slice. Nothing else is ever removed.
pub fn is_cap_override(path: &str) -> bool {
    let Some((dir, file)) = path.rsplit_once('/') else {
        return false;
    };
    format!("{dir}/").ends_with(CONTROL_DIR)
        && LIMITS.iter().any(|l| file == format!("50-{l}.conf"))
}

/// Remove the cap's overrides and reload the manager, which applies the
/// configured limits again. Returns the files removed.
pub fn restore(overrides: &[String]) -> Result<Vec<String>, Error> {
    let mut removed = Vec::new();
    for path in overrides.iter().filter(|p| is_cap_override(p)) {
        match std::fs::remove_file(path) {
            Ok(()) => removed.push(path.clone()),
            // Gone already (another `on`, a logout): the goal is met.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::Remove(path.clone(), e)),
        }
    }
    // The directory goes too once empty; anything else in it stays, and so
    // does the directory.
    for dir in removed
        .iter()
        .filter_map(|p| p.rsplit_once('/').map(|(d, _)| d))
    {
        let _ = std::fs::remove_dir(dir);
    }
    run(&reload_argv())?;
    Ok(removed)
}

/// Run an argv built above and return its stdout and stderr, trimmed.
pub fn run(argv: &[String]) -> Result<(String, String), Error> {
    let (program, rest) = argv
        .split_first()
        .ok_or_else(|| Error::Failed("empty command".to_owned()))?;
    let out = Command::new(program)
        .args(rest)
        .output()
        .map_err(Error::Spawn)?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    if out.status.success() {
        Ok((stdout, stderr))
    } else {
        Err(Error::Failed(if stderr.is_empty() {
            stdout
        } else {
            stderr
        }))
    }
}

/// Ask the user manager for the slice's state.
pub fn status() -> Result<Status, Error> {
    let mut argv: Vec<String> = ["systemctl", "--user", "show", SLICE]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    for p in [
        "FragmentPath",
        "DropInPaths",
        "MemoryHigh",
        "MemoryMax",
        "MemorySwapMax",
        "MemoryCurrent",
        "MemorySwapCurrent",
    ] {
        argv.push("-p".to_owned());
        argv.push(p.to_owned());
    }
    let (show, _) = run(&argv)?;
    let fragment = property(&show, "FragmentPath").unwrap_or_default();
    let configured = if fragment.is_empty() {
        None
    } else {
        Some(
            std::fs::read_to_string(&fragment)
                .map(|text| parse_configured(&text))
                .unwrap_or_default(),
        )
    };
    Ok(build(&show, configured))
}

/// The status a `systemctl show` text describes, with the limits parsed from
/// the unit file. Split from `status` so it can be tested without a manager.
fn build(show: &str, configured: Option<Configured>) -> Status {
    let fragment = property(show, "FragmentPath").unwrap_or_default();
    let override_paths: Vec<String> = property(show, "DropInPaths")
        .unwrap_or_default()
        .split_whitespace()
        .filter(|p| is_cap_override(p))
        .map(str::to_owned)
        .collect();
    // A runtime override lives under $XDG_RUNTIME_DIR (/run/user/<uid>); one
    // anywhere else is in the config directory and survives a logout.
    let override_persistent = override_paths.iter().any(|p| !p.starts_with("/run/"));
    let state = if fragment.is_empty() {
        State::NotConfigured
    } else if override_paths.is_empty() {
        State::Capped
    } else {
        State::Lifted
    };
    Status {
        state,
        unit: SLICE,
        limits: Limits {
            memory_high: bytes(property(show, "MemoryHigh").as_deref()),
            memory_max: bytes(property(show, "MemoryMax").as_deref()),
            memory_swap_max: bytes(property(show, "MemorySwapMax").as_deref()),
        },
        configured,
        memory_current: bytes(property(show, "MemoryCurrent").as_deref()),
        swap_current: bytes(property(show, "MemorySwapCurrent").as_deref()),
        override_paths,
        override_persistent,
    }
}

/// One `Key=value` line of `systemctl show`.
fn property(show: &str, key: &str) -> Option<String> {
    show.lines().find_map(|line| {
        line.strip_prefix(key)
            .and_then(|rest| rest.strip_prefix('='))
            .map(|v| v.trim().to_owned())
    })
}

/// A byte count from `systemctl show`: a number, or `infinity` and
/// `[not set]` (no limit, or no usage to report), which are `None`.
/// u64::MAX is how the manager spells "no limit" in a few versions too.
fn bytes(value: Option<&str>) -> Option<u64> {
    value
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&n| n != u64::MAX)
}

/// The cap as memory.nix wrote it, read from the `[Slice]` section.
fn parse_configured(unit: &str) -> Configured {
    let mut c = Configured::default();
    let mut in_slice = false;
    for line in unit.lines().map(str::trim) {
        if line.starts_with('[') {
            in_slice = line == "[Slice]";
            continue;
        }
        if !in_slice {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = Some(value.trim().to_owned());
        match key.trim() {
            "MemoryHigh" => c.memory_high = value,
            "MemoryMax" => c.memory_max = value,
            "MemorySwapMax" => c.memory_swap_max = value,
            _ => {}
        }
    }
    c
}

/// Bytes for a human: binary units with one decimal, as `free -h` shows them.
pub fn human_bytes(n: Option<u64>) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let Some(n) = n else {
        return "none".to_owned();
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a display value with one decimal; memory sizes are far below 2^52"
    )]
    let mut v = n as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPPED: &str = "\
FragmentPath=/etc/systemd/user/app-browsers.slice
DropInPaths=/nix/store/x-user-units/slice.d/overrides.conf
MemoryCurrent=13958643712
MemorySwapCurrent=[not set]
MemoryHigh=16642998272
MemoryMax=19971597926
MemorySwapMax=8321499136
";

    #[test]
    fn capped_reads_limits_and_usage() {
        let s = build(CAPPED, None);
        assert_eq!(s.state, State::Capped);
        assert_eq!(s.limits.memory_high, Some(16_642_998_272));
        assert_eq!(s.limits.memory_swap_max, Some(8_321_499_136));
        assert_eq!(s.memory_current, Some(13_958_643_712));
        assert_eq!(s.swap_current, None);
        assert!(s.override_paths.is_empty());
    }

    #[test]
    fn a_control_drop_in_means_lifted() {
        let show = "\
FragmentPath=/etc/systemd/user/app-browsers.slice
DropInPaths=/run/user/1000/systemd/user.control/app-browsers.slice.d/50-MemoryHigh.conf /nix/store/x-user-units/slice.d/overrides.conf
MemoryHigh=infinity
MemoryMax=infinity
MemorySwapMax=infinity
";
        let s = build(show, None);
        assert_eq!(s.state, State::Lifted);
        assert_eq!(s.limits.memory_max, None);
        assert_eq!(s.override_paths.len(), 1);
        assert!(!s.override_persistent);
    }

    #[test]
    fn an_override_in_the_config_directory_is_persistent() {
        let show = "\
FragmentPath=/etc/systemd/user/app-browsers.slice
DropInPaths=/home/u/.config/systemd/user.control/app-browsers.slice.d/50-MemoryMax.conf
";
        let s = build(show, None);
        assert_eq!(s.state, State::Lifted);
        assert!(s.override_persistent);
    }

    #[test]
    fn no_unit_file_is_not_configured() {
        // A slice systemd loads on demand has no fragment.
        let show =
            "FragmentPath=\nDropInPaths=/nix/store/x/slice.d/overrides.conf\nMemoryMax=infinity\n";
        assert_eq!(build(show, None).state, State::NotConfigured);
    }

    #[test]
    fn configured_limits_come_from_the_slice_section_only() {
        let unit = "[Unit]\nDescription=Web browsers\nMemoryMax=1\n\n[Slice]\nMemoryHigh=50%\nMemoryMax=60%\nMemorySwapMax=50%\n";
        let c = parse_configured(unit);
        assert_eq!(c.memory_high.as_deref(), Some("50%"));
        assert_eq!(c.memory_max.as_deref(), Some("60%"));
        assert_eq!(c.memory_swap_max.as_deref(), Some("50%"));
    }

    #[test]
    fn infinity_and_max_are_no_limit() {
        assert_eq!(bytes(Some("infinity")), None);
        assert_eq!(bytes(Some("18446744073709551615")), None);
        assert_eq!(bytes(Some("[not set]")), None);
        assert_eq!(bytes(Some("1024")), Some(1024));
    }

    #[test]
    fn argv_is_what_the_manual_documents() {
        assert_eq!(
            lift_argv().join(" "),
            "systemctl --user set-property --runtime app-browsers.slice \
             MemoryHigh=infinity MemoryMax=infinity MemorySwapMax=infinity"
        );
        assert_eq!(reload_argv().join(" "), "systemctl --user daemon-reload");
    }

    #[test]
    fn only_the_caps_own_overrides_count() {
        let ours = "/run/user/1000/systemd/user.control/app-browsers.slice.d/50-MemoryMax.conf";
        assert!(is_cap_override(ours));
        assert!(is_cap_override(
            "/home/u/.config/systemd/user.control/app-browsers.slice.d/50-MemorySwapMax.conf"
        ));
        // The user's own drop-in for the slice, another property set by
        // set-property, and another unit's override are none of ours.
        assert!(!is_cap_override(
            "/home/u/.config/systemd/user/app-browsers.slice.d/50-MemoryMax.conf"
        ));
        assert!(!is_cap_override(
            "/run/user/1000/systemd/user.control/app-browsers.slice.d/50-CPUWeight.conf"
        ));
        assert!(!is_cap_override(
            "/run/user/1000/systemd/user.control/other.slice.d/50-MemoryMax.conf"
        ));
        let show = format!(
            "FragmentPath=/etc/systemd/user/app-browsers.slice\n\
             DropInPaths=/home/u/.config/systemd/user/app-browsers.slice.d/mine.conf {ours}\n"
        );
        assert_eq!(build(&show, None).override_paths, vec![ours.to_owned()]);
        let mine_only = "FragmentPath=/etc/systemd/user/app-browsers.slice\n\
             DropInPaths=/home/u/.config/systemd/user/app-browsers.slice.d/mine.conf\n";
        assert_eq!(build(mine_only, None).state, State::Capped);
    }

    #[test]
    fn human_bytes_uses_binary_units() {
        assert_eq!(human_bytes(None), "none");
        assert_eq!(human_bytes(Some(512)), "512 B");
        assert_eq!(human_bytes(Some(16_642_998_272)), "15.5 GiB");
    }
}

// Rust guideline compliant 2026-05-18
