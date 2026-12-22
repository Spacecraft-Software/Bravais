// SPDX-License-Identifier: GPL-3.0-or-later
//
// Directory trees compared, copied and removed the way the NAR format sees
// them: a regular file is its bytes plus the executable bit, a symlink is its
// target, a directory is its sorted entries. Read and write bits and times
// are ignored, so a read-only store tree and its writable worktree copy
// compare equal — the property `nix hash path` gave the Nushell version.

use std::fs;
use std::io;
use std::os::unix::fs::{symlink, PermissionsExt as _};
use std::path::Path;

/// The owner's executable bit: the one mode bit NAR records.
const OWNER_EXEC: u32 = 0o100;

/// Whether the trees at `a` and `b` have the same NAR serialization.
/// A missing path is an error: the caller tells "missing" apart before it asks.
pub fn same(a: &Path, b: &Path) -> io::Result<bool> {
    let (ma, mb) = (fs::symlink_metadata(a)?, fs::symlink_metadata(b)?);
    let (ta, tb) = (ma.file_type(), mb.file_type());
    if ta.is_symlink() || tb.is_symlink() {
        return Ok(ta.is_symlink() && tb.is_symlink() && fs::read_link(a)? == fs::read_link(b)?);
    }
    if ta.is_file() || tb.is_file() {
        return Ok(ta.is_file()
            && tb.is_file()
            && (ma.permissions().mode() & OWNER_EXEC != 0)
                == (mb.permissions().mode() & OWNER_EXEC != 0)
            && ma.len() == mb.len()
            && fs::read(a)? == fs::read(b)?);
    }
    if !(ta.is_dir() && tb.is_dir()) {
        // A socket, FIFO or device: NAR cannot hold one, so neither may we.
        return Err(io::Error::other(format!(
            "{} or {} is not a file, directory or symlink",
            a.display(),
            b.display()
        )));
    }
    let (na, nb) = (names(a)?, names(b)?);
    if na != nb {
        return Ok(false);
    }
    for n in &na {
        if !same(&a.join(n), &b.join(n))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The sorted entry names of a directory.
fn names(dir: &Path) -> io::Result<Vec<std::ffi::OsString>> {
    let mut v = fs::read_dir(dir)?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<io::Result<Vec<_>>>()?;
    v.sort_unstable();
    Ok(v)
}

/// Copy the tree at `src` to `dest`, which must not exist. Files come out
/// `0644`, or `0755` when executable: a store tree is read-only, and a copy
/// that kept that would make a later `git checkout` or edit fail with EACCES.
pub fn copy(src: &Path, dest: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    let ft = meta.file_type();
    if ft.is_symlink() {
        symlink(fs::read_link(src)?, dest)
    } else if ft.is_dir() {
        fs::create_dir(dest)?;
        for n in names(src)? {
            copy(&src.join(&n), &dest.join(&n))?;
        }
        Ok(())
    } else if ft.is_file() {
        fs::copy(src, dest)?;
        let mode = if meta.permissions().mode() & OWNER_EXEC == 0 {
            0o644
        } else {
            0o755
        };
        fs::set_permissions(dest, fs::Permissions::from_mode(mode))
    } else {
        Err(io::Error::other(format!(
            "{} is not a file, directory or symlink",
            src.display()
        )))
    }
}

/// Remove `path`, whatever it is, if it exists. A directory that holds
/// read-only files is removed regardless (their mode does not matter on
/// Linux; the directory's own write bit does, and is restored first).
pub fn remove(path: &Path) -> io::Result<()> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if meta.is_dir() {
        make_dirs_writable(path)?;
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// Give every directory under `dir` (itself included) the owner write bit.
fn make_dirs_writable(dir: &Path) -> io::Result<()> {
    let mode = fs::metadata(dir)?.permissions().mode();
    if mode & 0o200 == 0 {
        fs::set_permissions(dir, fs::Permissions::from_mode(mode | 0o700))?;
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            make_dirs_writable(&entry.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A fresh, empty scratch directory for one test.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sync-skills-{}-{name}", std::process::id()));
        let _ = remove(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample(root: &Path) {
        fs::create_dir_all(root.join("refs")).unwrap();
        fs::write(root.join("SKILL.md"), "---\nname: x\n---\n").unwrap();
        fs::write(root.join("refs/run.sh"), "#!/bin/sh\n").unwrap();
        fs::set_permissions(root.join("refs/run.sh"), fs::Permissions::from_mode(0o555)).unwrap();
        fs::set_permissions(root.join("SKILL.md"), fs::Permissions::from_mode(0o444)).unwrap();
        symlink("../SKILL.md", root.join("refs/link")).unwrap();
    }

    #[test]
    fn a_copy_is_the_same_tree_and_writable() {
        let d = scratch("copy");
        sample(&d.join("src"));
        copy(&d.join("src"), &d.join("dest")).unwrap();
        assert!(same(&d.join("src"), &d.join("dest")).unwrap());
        let mode = |p: &str| fs::metadata(d.join(p)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode("dest/SKILL.md"), 0o644);
        assert_eq!(mode("dest/refs/run.sh"), 0o755);
        assert_eq!(
            fs::read_link(d.join("dest/refs/link")).unwrap(),
            Path::new("../SKILL.md")
        );
        remove(&d).unwrap();
    }

    #[test]
    fn content_exec_bit_names_and_links_all_count() {
        let d = scratch("diff");
        let (a, b) = (d.join("a"), d.join("b"));
        sample(&a);
        copy(&a, &b).unwrap();

        fs::write(b.join("SKILL.md"), "---\nname: y\n---\n").unwrap();
        assert!(!same(&a, &b).unwrap(), "content");
        fs::write(b.join("SKILL.md"), "---\nname: x\n---\n").unwrap();
        assert!(same(&a, &b).unwrap(), "read/write bits are ignored");

        fs::set_permissions(b.join("refs/run.sh"), fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!same(&a, &b).unwrap(), "executable bit");
        fs::set_permissions(b.join("refs/run.sh"), fs::Permissions::from_mode(0o700)).unwrap();
        assert!(same(&a, &b).unwrap());

        fs::set_permissions(b.join("SKILL.md"), fs::Permissions::from_mode(0o654)).unwrap();
        assert!(same(&a, &b).unwrap(), "a group-only executable bit");

        fs::write(b.join("extra.md"), "").unwrap();
        assert!(!same(&a, &b).unwrap(), "an added file");
        fs::remove_file(b.join("extra.md")).unwrap();

        fs::remove_file(b.join("refs/link")).unwrap();
        symlink("../other", b.join("refs/link")).unwrap();
        assert!(!same(&a, &b).unwrap(), "a symlink target");
        remove(&d).unwrap();
    }

    #[test]
    fn remove_takes_read_only_trees_and_missing_paths() {
        let d = scratch("remove");
        sample(&d.join("t"));
        fs::set_permissions(d.join("t/refs"), fs::Permissions::from_mode(0o555)).unwrap();
        remove(&d.join("t")).unwrap();
        assert!(!d.join("t").exists());
        remove(&d.join("never-there")).unwrap();
        remove(&d).unwrap();
    }
}
