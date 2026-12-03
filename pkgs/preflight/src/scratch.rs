// SPDX-License-Identifier: GPL-3.0-or-later
//
// Health of the builder's scratch space, `/mnt/nix-tmp`.
//
// Every build this tool starts writes there (`nix.settings.build-dir`, see
// `modules/core/nix-tmp.nix`), and it is a loop-mounted ext4 image on a USB
// drive. On 2026-12-02 that drive dropped off the bus mid-build. The loop kept
// pointing at the vanished drive's image, the build blocked on it for hours
// with no CPU and no output, and the next rebuild failed in seconds because
// the kernel had remounted the ext4 read-only. Neither failure said anything
// about a drive.
//
// So this module answers one question -- can a build use the scratch space
// right now? -- before the rebuild (`build-scratch` step) and every couple of
// seconds while it runs (the watchdog in `ui::run_guarded`). Since the module
// change of the same date (constraint #59) a disconnect also unmounts the
// scratch, and builds fall back to a plain directory on the system disk; the
// watchdog notices that too, because a build already running had its files on
// the drive.
//
// Read-only on purpose: everything comes from `/proc/self/mountinfo` and
// sysfs, so the check needs no privilege and runs under `--dry` as well.

use std::path::Path;

/// The scratch mount point (`mountAt` in `modules/core/nix-tmp.nix`).
pub const PATH: &str = "/mnt/nix-tmp";

/// The unit that mounts it; restarting it unmounts a dead image and mounts the
/// drive's current one (`--repair-scratch`).
pub const UNIT: &str = "nix-tmp-loop.service";

/// How often the watchdog re-reads the mount table while a build runs.
pub const WATCH_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Health {
    /// Nothing is mounted: builds use the plain directory on the system disk.
    Fallback,
    /// The loop image is mounted read-write and its backing file is present.
    Mounted,
    /// A build here would fail or hang; the reason, written for the user.
    Broken(String),
}

impl Health {
    /// One line for the step detail.
    pub fn describe(&self) -> String {
        match self {
            Self::Fallback => "system disk (build drive not mounted)".to_owned(),
            Self::Mounted => "loop image on the build drive".to_owned(),
            Self::Broken(why) => why.clone(),
        }
    }
}

/// The parts of one `/proc/self/mountinfo` line this check reads.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    options: String,
    fstype: String,
    source: String,
    super_options: String,
}

/// Check the scratch space now.
pub fn check() -> Health {
    let Ok(info) = std::fs::read_to_string("/proc/self/mountinfo") else {
        // Not Linux, or /proc missing: nothing to say either way.
        return Health::Fallback;
    };
    classify(find(&info, PATH).as_ref(), backing_file, |p| {
        Path::new(p).exists()
    })
}

/// What the watchdog reports, given the state before the build started.
///
/// Only a scratch that WAS mounted can be lost under a running build. One that
/// started on the system disk has nothing on the drive, so a drive appearing
/// or vanishing meanwhile is not this build's problem.
pub fn lost(before: &Health, now: &Health) -> Option<String> {
    if *before != Health::Mounted {
        return None;
    }
    match now {
        Health::Mounted => None,
        Health::Fallback => Some(format!(
            "{PATH} was unmounted while building (the build drive went away); \
             the build's files were on it"
        )),
        Health::Broken(why) => Some(why.clone()),
    }
}

/// The topmost mount at `mount_point`, if any. A later line in mountinfo is
/// mounted over an earlier one at the same point, so the last match wins.
fn find(info: &str, mount_point: &str) -> Option<Entry> {
    info.lines()
        .filter_map(parse)
        .rfind(|(at, _)| at == mount_point)
        .map(|(_, e)| e)
}

/// One mountinfo line: `id parent maj:min root MOUNT OPTIONS [optional…] -
/// FSTYPE SOURCE SUPER_OPTIONS` (proc(5)). Mount points escape space, tab,
/// newline and backslash as octal.
fn parse(line: &str) -> Option<(String, Entry)> {
    let (left, right) = line.split_once(" - ")?;
    let mut l = left.split(' ');
    let at = unescape(l.nth(4)?);
    let options = l.next()?.to_owned();
    let mut r = right.split(' ');
    let fstype = r.next()?.to_owned();
    let source = unescape(r.next()?);
    let super_options = r.next().unwrap_or_default().to_owned();
    Some((
        at,
        Entry {
            options,
            fstype,
            source,
            super_options,
        },
    ))
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let octal = b.get(i + 1..i + 4).and_then(|d| {
            let v = d.iter().try_fold(0_u32, |acc, c| {
                (b'0'..=b'7')
                    .contains(c)
                    .then(|| acc * 8 + u32::from(c - b'0'))
            })?;
            u8::try_from(v).ok()
        });
        if let (b'\\', Some(byte)) = (b[i], octal) {
            out.push(byte);
            i += 4;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The file behind `/dev/loopN`, from sysfs. `None` for anything that is not a
/// loop device, or when the kernel does not say.
fn backing_file(source: &str) -> Option<String> {
    // Only `loop` + digits: whoever creates a mount picks its source string,
    // and it is about to become part of a path.
    let dev = source.strip_prefix("/dev/")?;
    let n = dev.strip_prefix("loop")?;
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let raw = std::fs::read_to_string(format!("/sys/block/{dev}/loop/backing_file")).ok()?;
    Some(raw.trim_end_matches('\n').to_owned())
}

fn classify(
    entry: Option<&Entry>,
    backing: impl Fn(&str) -> Option<String>,
    exists: impl Fn(&str) -> bool,
) -> Health {
    let Some(e) = entry else {
        return Health::Fallback;
    };
    let read_only = |opts: &str| opts.split(',').any(|o| o == "ro" || o == "emergency_ro");
    if read_only(&e.options) || read_only(&e.super_options) {
        return Health::Broken(format!(
            "{PATH} is read-only: the kernel stopped writing to it after I/O errors \
             (usually the build drive disconnecting)"
        ));
    }
    // Anything mounted here other than a loop image is not the build drive:
    // a stray tmpfs would put a 50 GiB build in RAM.
    let Some(file) = backing(&e.source) else {
        return Health::Broken(format!(
            "{PATH} has {} from {} mounted, not the build drive's loop image",
            e.fstype, e.source
        ));
    };
    // The kernel marks an unlinked backing file; a vanished drive leaves a
    // path that no longer resolves (it is relative to the dead mount).
    let path = file.strip_suffix(" (deleted)").unwrap_or(&file);
    if file.ends_with(" (deleted)") || !exists(path) {
        return Health::Broken(format!(
            "{PATH} is a loop over {path}, which no longer exists: the build drive \
             was disconnected and the old image is still attached"
        ));
    }
    Health::Mounted
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEALTHY: &str = "\
22 1 0:21 / / rw,relatime shared:1 - tmpfs tmpfs rw,size=16777216k
95 22 259:5 /nix /nix rw,noatime shared:40 - ext4 /dev/nvme0n1p5 rw
512 22 8:17 / /run/media/mj/Expansion rw,nosuid,nodev,relatime shared:300 - exfat /dev/sdb1 rw,uid=1000
530 22 7:0 / /mnt/nix-tmp rw,relatime shared:310 - ext4 /dev/loop0 rw
";

    #[expect(
        clippy::unnecessary_wraps,
        reason = "stands in for backing_file, which returns an Option"
    )]
    fn loop0(_: &str) -> Option<String> {
        Some("/run/media/mj/Expansion/nix-tmp.img".to_owned())
    }

    #[test]
    fn a_healthy_loop_is_mounted() {
        let e = find(HEALTHY, PATH);
        assert_eq!(classify(e.as_ref(), loop0, |_| true), Health::Mounted);
    }

    #[test]
    fn no_mount_is_the_system_disk_fallback() {
        let info = HEALTHY.lines().take(3).collect::<Vec<_>>().join("\n");
        assert_eq!(find(&info, PATH), None);
        assert_eq!(classify(None, loop0, |_| true), Health::Fallback);
    }

    #[test]
    fn the_2026_12_03_emergency_read_only_mount_is_broken() {
        let info =
            "530 22 7:0 / /mnt/nix-tmp rw,relatime shared:310 - ext4 /dev/loop0 rw,emergency_ro\n";
        let e = find(info, PATH);
        assert!(
            matches!(classify(e.as_ref(), loop0, |_| true), Health::Broken(m) if m.contains("read-only"))
        );
    }

    #[test]
    fn a_mount_that_is_not_a_loop_image_is_broken() {
        let info = "530 22 0:99 / /mnt/nix-tmp rw,relatime - tmpfs tmpfs rw,size=8g\n";
        let e = find(info, PATH);
        assert!(
            matches!(classify(e.as_ref(), |_| None, |_| true), Health::Broken(m) if m.contains("tmpfs"))
        );
    }

    #[test]
    fn a_plain_ro_mount_is_broken() {
        let info = "530 22 7:0 / /mnt/nix-tmp ro,relatime shared:310 - ext4 /dev/loop0 ro\n";
        assert!(matches!(
            classify(find(info, PATH).as_ref(), loop0, |_| true),
            Health::Broken(_)
        ));
    }

    #[test]
    fn a_vanished_backing_image_is_broken_even_while_still_rw() {
        // What losetup showed after the drive dropped: the path is relative to
        // the detached mount and resolves to nothing.
        let e = find(HEALTHY, PATH);
        let gone = |_: &str| Some("/nix-tmp.img".to_owned());
        assert!(
            matches!(classify(e.as_ref(), gone, |p| p != "/nix-tmp.img"), Health::Broken(m) if m.contains("/nix-tmp.img"))
        );
    }

    #[test]
    fn a_deleted_backing_file_is_broken() {
        let e = find(HEALTHY, PATH);
        let deleted = |_: &str| Some("/run/media/mj/Expansion/nix-tmp.img (deleted)".to_owned());
        assert!(matches!(
            classify(e.as_ref(), deleted, |_| true),
            Health::Broken(_)
        ));
    }

    #[test]
    fn the_topmost_mount_wins() {
        let info =
            format!("{HEALTHY}600 530 7:1 / /mnt/nix-tmp ro,relatime - ext4 /dev/loop1 ro\n");
        assert_eq!(
            find(&info, PATH).map(|e| e.source),
            Some("/dev/loop1".to_owned())
        );
    }

    #[test]
    fn escaped_mount_points_are_decoded() {
        let info = "1 2 3:4 / /mnt/a\\040b rw - ext4 /dev/x rw\n";
        assert!(find(info, "/mnt/a b").is_some());
    }

    #[test]
    fn the_watchdog_fires_only_for_a_scratch_that_was_mounted() {
        let broken = Health::Broken("x".into());
        assert_eq!(lost(&Health::Mounted, &Health::Mounted), None);
        assert!(lost(&Health::Mounted, &Health::Fallback).is_some());
        assert_eq!(lost(&Health::Mounted, &broken), Some("x".into()));
        assert_eq!(lost(&Health::Fallback, &Health::Fallback), None);
        assert_eq!(lost(&Health::Fallback, &broken), None);
        assert_eq!(lost(&broken, &Health::Fallback), None);
    }
}
