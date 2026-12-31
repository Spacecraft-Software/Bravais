// SPDX-License-Identifier: GPL-3.0-or-later
//
// What a change request means: the level syntax and the new raw value. Shared
// by the command line and the terminal UI, so both obey the same floor.
//
// Rust guideline compliant 2026-05-18

use std::str::FromStr;

use crate::backlight::{to_percent, to_raw, Backlight};

/// The lowest percentage anything but `--force` can reach: a panel at zero is
/// black, and the control to bring it back is on that panel.
pub const FLOOR: u8 = 1;

/// A requested level: `40`, `40%`, `+10`, `-10%`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// This percentage.
    To(u8),
    /// This many points brighter.
    Up(u8),
    /// This many points dimmer.
    Down(u8),
}

impl FromStr for Level {
    type Err = String;

    /// Accepts a fraction too (`45.0`), which is what a slider widget sends.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || format!("{s:?} is not a level; use 0-100, +N or -N");
        let text = s.trim().strip_suffix('%').unwrap_or(s.trim());
        let (sign, digits) = match text.strip_prefix(['+', '-']) {
            Some(rest) => (text.chars().next(), rest),
            None => (None, text),
        };
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let all_digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
        if whole.is_empty() || !all_digits(whole) || !all_digits(fraction) {
            return Err(bad());
        }
        let round_up = u32::from(fraction.starts_with(['5', '6', '7', '8', '9']));
        let value = whole
            .parse::<u32>()
            .ok()
            .and_then(|v| v.checked_add(round_up))
            .and_then(|v| u8::try_from(v).ok())
            .filter(|v| *v <= 100)
            .ok_or_else(bad)?;
        Ok(match sign {
            Some('+') => Self::Up(value),
            Some(_) => Self::Down(value),
            None => Self::To(value),
        })
    }
}

/// The raw value `level` asks for on `light`. `allow_off` lifts the floor for
/// an explicit `0`; relative steps never go below it.
pub fn target(light: &Backlight, level: Level, allow_off: bool) -> u64 {
    let now = light.percent();
    let percent = match level {
        Level::To(0) if allow_off => return 0,
        // A zero step asks for no change; going through a percentage would
        // round the raw level. Below the floor it is still lifted.
        Level::Up(0) | Level::Down(0) if light.raw >= to_raw(FLOOR, light.max) => return light.raw,
        Level::To(p) => p,
        Level::Up(step) => now.saturating_add(step),
        Level::Down(step) => now.saturating_sub(step),
    };
    let raw = to_raw(percent.clamp(FLOOR, 100), light.max);
    // On a panel with few raw steps, rounding can land where it started.
    match level {
        Level::Up(s) if s > 0 && raw <= light.raw => light.raw.saturating_add(1).min(light.max),
        Level::Down(s) if s > 0 && raw >= light.raw && to_percent(light.raw, light.max) > FLOOR => {
            light.raw.saturating_sub(1).max(1)
        }
        _ => raw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn light(raw: u64, max: u64) -> Backlight {
        Backlight {
            name: "t".to_owned(),
            dir: PathBuf::new(),
            raw,
            max,
        }
    }

    #[test]
    fn the_syntax() {
        assert_eq!("40".parse(), Ok(Level::To(40)));
        assert_eq!("45.6".parse(), Ok(Level::To(46)));
        assert_eq!("+10%".parse(), Ok(Level::Up(10)));
        assert_eq!("-5".parse(), Ok(Level::Down(5)));
        for bad in ["", "101", "-", "1e2", "5.x", "++5", "bright"] {
            assert!(bad.parse::<Level>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn nothing_but_force_reaches_black() {
        let l = light(500, 1000);
        assert_eq!(target(&l, Level::To(0), false), 10);
        assert_eq!(target(&l, Level::Down(100), false), 10);
        assert_eq!(target(&l, Level::To(0), true), 0);
    }

    #[test]
    fn a_zero_step_leaves_the_raw_level_alone() {
        let l = light(501, 1000);
        assert_eq!(target(&l, Level::Up(0), false), 501);
        assert_eq!(target(&l, Level::Down(0), false), 501);
        assert_eq!(target(&light(0, 1000), Level::Up(0), false), 10);
        // Raw 5 of 1000 reads as 1 % but is still below the floor's raw level.
        assert_eq!(target(&light(5, 1000), Level::Up(0), false), 10);
    }

    #[test]
    fn a_step_always_moves_a_coarse_panel() {
        let l = light(3, 7);
        assert_eq!(target(&l, Level::Up(1), false), 4);
        assert_eq!(target(&l, Level::Down(1), false), 2);
        assert_eq!(target(&light(7, 7), Level::Up(5), false), 7);
        assert_eq!(target(&light(1, 7), Level::Down(5), false), 1);
    }
}
