// SPDX-License-Identifier: GPL-3.0-or-later
//
// The touchpad as the kernel describes it, read from /sys/class/input.
//
// Every input device has a directory `inputN` with its `name`, its
// capability bitmaps and, since Linux 5.6, an `inhibited` attribute. Writing
// `1` makes the input core drop every event from the device and stop calling
// its driver; `0` brings it back. Because that happens below evdev, libinput
// and every compositor see the touchpad go quiet at once (X11 and Wayland
// alike), and no desktop's own touchpad setting is involved.
//
// A touchpad is an input device that reports `BTN_TOOL_FINGER` and is not a
// direct (touch screen) device. The TrackPoint reports neither a finger tool
// nor an absolute position, so it keeps working while the touchpad is off.
//
// Standard §3.1: no `unwrap`/`expect` on a fallible runtime path, and no
// `unsafe` at all: the whole tool is file reads and one file write.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// `BTN_TOOL_FINGER` (linux/input-event-codes.h): a finger is on the surface.
const BTN_TOOL_FINGER: usize = 0x145;
/// `INPUT_PROP_DIRECT`: the device is a touch screen, not a pad.
const INPUT_PROP_DIRECT: usize = 1;
/// `INPUT_PROP_POINTER`: the device moves a pointer.
const INPUT_PROP_POINTER: usize = 0;

/// The directory the kernel publishes input devices in.
pub const DEFAULT_ROOT: &str = "/sys/class/input";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Touchpad {
    /// The kernel's name for the device, e.g. `Synaptics TM3418-002`.
    pub name: String,
    /// `<root>/inputN`.
    pub dir: PathBuf,
    /// Whether the kernel is dropping the device's events now.
    pub inhibited: bool,
}

impl Touchpad {
    /// The sysfs attribute that switches the device.
    pub fn flag(&self) -> PathBuf {
        self.dir.join("inhibited")
    }

    /// Switch the device. Writes the attribute only; a device that is already
    /// in the requested state is still written, which the kernel treats as a
    /// no-op.
    pub fn set_inhibited(&self, inhibited: bool) -> io::Result<()> {
        fs::write(self.flag(), if inhibited { "1\n" } else { "0\n" })
    }
}

/// Bit `n` of a sysfs capability bitmap: space-separated hexadecimal words of
/// one `unsigned long` each (64 bits on x86-64), most significant word first.
pub fn bit_set(bitmap: &str, n: usize) -> bool {
    bitmap
        .split_whitespace()
        .rev()
        .nth(n / 64)
        .and_then(|w| u64::from_str_radix(w, 16).ok())
        .is_some_and(|w| (w >> (n % 64)) & 1 == 1)
}

fn read(dir: &Path, rel: &str) -> Option<String> {
    fs::read_to_string(dir.join(rel)).ok()
}

/// Every touchpad under `root`, sorted by directory name so the order is the
/// same on every run.
pub fn scan(root: &Path) -> Vec<Touchpad> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("input"))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    dirs.into_iter().filter_map(|dir| probe(&dir)).collect()
}

fn probe(dir: &Path) -> Option<Touchpad> {
    let key = read(dir, "capabilities/key")?;
    let props = read(dir, "properties")?;
    if !bit_set(&key, BTN_TOOL_FINGER)
        || bit_set(&props, INPUT_PROP_DIRECT)
        || !bit_set(&props, INPUT_PROP_POINTER)
    {
        return None;
    }
    // A kernel older than 5.6 has no `inhibited`; it is not a touchpad this
    // tool can switch, so it is left out rather than listed and failed later.
    let flag = read(dir, "inhibited")?;
    Some(Touchpad {
        name: read(dir, "name")?.trim().to_owned(),
        dir: dir.to_path_buf(),
        inhibited: flag.trim() == "1",
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A scratch directory under the system temp dir, removed on drop.
    #[derive(Debug)]
    pub struct Scratch(pub PathBuf);

    impl Scratch {
        pub fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "steelbore-touchpad-toggle-{tag}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch dir");
            Self(dir)
        }

        /// One fake `inputN`.
        pub fn device(&self, n: u32, name: &str, key: &str, props: &str, inhibited: bool) {
            let d = self.0.join(format!("input{n}"));
            fs::create_dir_all(d.join("capabilities")).expect("capabilities dir");
            fs::write(d.join("name"), format!("{name}\n")).expect("name");
            fs::write(d.join("capabilities/key"), format!("{key}\n")).expect("key");
            fs::write(d.join("properties"), format!("{props}\n")).expect("props");
            fs::write(d.join("inhibited"), if inhibited { "1\n" } else { "0\n" }).expect("flag");
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A `ThinkPad` touchpad's key bitmap (`BTN_TOUCH`, `BTN_TOOL_FINGER`,
    /// `BTN_LEFT`, ...) and the `TrackPoint`'s.
    const PAD_KEY: &str = "e520 10000 0 0 0 0";
    const POINT_KEY: &str = "1f0000 0 0 0 0";

    #[test]
    fn bit_lookup_reads_the_high_words_first() {
        // 0x145 = 325 = word 5 (counted from the right), bit 5.
        assert!(bit_set("20 0 0 0 0 0", 5 + 64 * 5));
        assert!(!bit_set("20 0 0 0 0 0", 4 + 64 * 5));
        assert!(!bit_set("20", 400), "past the last word is clear");
        assert!(!bit_set("zz", 0), "a malformed word is clear");
    }

    #[test]
    fn a_finger_tool_pointer_is_a_touchpad_and_a_trackpoint_is_not() {
        let s = Scratch::new("scan");
        s.device(3, "Synaptics TM3418-002", PAD_KEY, "5", false);
        s.device(4, "TPPS/2 Elan TrackPoint", POINT_KEY, "21", false);
        // 0x2 = INPUT_PROP_DIRECT: a touch screen with finger tracking.
        s.device(5, "Touch Screen", PAD_KEY, "2", false);
        let found = scan(&s.0);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Synaptics TM3418-002");
        assert!(!found[0].inhibited);
    }

    #[test]
    fn set_inhibited_writes_the_flag_and_scan_reads_it_back() {
        let s = Scratch::new("set");
        s.device(3, "Pad", PAD_KEY, "5", false);
        let pad = &scan(&s.0)[0];
        pad.set_inhibited(true).expect("write");
        assert!(scan(&s.0)[0].inhibited);
        pad.set_inhibited(false).expect("write");
        assert!(!scan(&s.0)[0].inhibited);
    }

    #[test]
    fn a_missing_root_is_an_empty_list() {
        assert!(scan(Path::new("/nonexistent/steelbore-touchpad-toggle")).is_empty());
    }
}
