// SPDX-License-Identifier: GPL-3.0-or-later
//
// The kernel's backlight class: find the panel, read its level, write it.
//
// `brightness` is group-writable by `video` through brightnessctl's udev rule
// (modules/desktops/shared.nix), so there is no root, setuid or daemon here.
// Percentages are linear in the raw value, as steelbore-beacon (the bar) and
// SwayOSD (the keys) compute them, so all three show the same number.
//
// Rust guideline compliant 2026-05-18

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Where the kernel lists backlight devices.
pub const DEFAULT_ROOT: &str = "/sys/class/backlight";

/// Preferred when several devices exist: the one the bar watches.
const PREFERRED: &str = "intel_backlight";

/// One backlight device and the levels read from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backlight {
    /// Kernel device name, such as `intel_backlight`.
    pub name: String,
    /// Sysfs directory of the device.
    pub dir: PathBuf,
    /// Current raw level.
    pub raw: u64,
    /// Highest raw level; never zero.
    pub max: u64,
}

impl Backlight {
    /// The level as a whole percentage of `max`, rounded.
    pub fn percent(&self) -> u8 {
        to_percent(self.raw, self.max)
    }

    /// Write a raw level, capped at `max`.
    pub fn write(&self, raw: u64) -> io::Result<()> {
        fs::write(self.dir.join("brightness"), raw.min(self.max).to_string())
    }
}

/// `raw` as a rounded percentage of `max`.
pub fn to_percent(raw: u64, max: u64) -> u8 {
    if max == 0 {
        return 0;
    }
    let pct = raw.min(max).saturating_mul(100).saturating_add(max / 2) / max;
    u8::try_from(pct.min(100)).unwrap_or(100)
}

/// The raw level for a percentage. Any percentage above zero gives at least
/// one raw step, so a small value never switches a coarse panel off.
pub fn to_raw(percent: u8, max: u64) -> u64 {
    if percent == 0 {
        return 0;
    }
    let raw = u64::from(percent.min(100))
        .saturating_mul(max)
        .saturating_add(50)
        / 100;
    raw.clamp(1, max.max(1))
}

/// Every readable backlight under `root`, the preferred one first.
pub fn scan(root: &Path) -> Vec<Backlight> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found: Vec<Backlight> = entries
        .filter_map(Result::ok)
        .filter_map(|e| read(&e.path()))
        .collect();
    found.sort_by_key(|b| (b.name != PREFERRED, b.name.clone()));
    found
}

fn read(dir: &Path) -> Option<Backlight> {
    let number = |file: &str| -> Option<u64> {
        fs::read_to_string(dir.join(file)).ok()?.trim().parse().ok()
    };
    let max = number("max_brightness").filter(|m| *m > 0)?;
    let raw = number("actual_brightness").or_else(|| number("brightness"))?;
    Some(Backlight {
        name: dir.file_name()?.to_string_lossy().into_owned(),
        dir: dir.to_path_buf(),
        raw,
        max,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_round_trips_on_a_fine_panel() {
        for p in 0..=100u8 {
            assert_eq!(to_percent(to_raw(p, 96_000), 96_000), p);
        }
    }

    #[test]
    fn a_small_percentage_never_switches_a_coarse_panel_off() {
        assert_eq!(to_raw(1, 7), 1);
        assert_eq!(to_raw(100, 7), 7);
    }

    #[test]
    fn hostile_numbers_do_not_overflow() {
        assert_eq!(to_percent(u64::MAX, u64::MAX), 1);
        assert_eq!(to_percent(5, 0), 0);
        assert!(to_raw(100, u64::MAX) >= 1);
    }

    #[test]
    fn overflow_checks_are_on() {
        let wrapped =
            std::panic::catch_unwind(|| std::hint::black_box(u8::MAX) + std::hint::black_box(1u8));
        assert!(
            wrapped.is_err(),
            "overflow checks are off (Standard §3.2.2)"
        );
    }
}
