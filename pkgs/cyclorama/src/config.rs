// SPDX-License-Identifier: GPL-3.0-or-later
//
// Where things are: the image library under $HOME, the Bravais checkout, and
// `lib/wallpaper.nix` in it — the one file that names the login wallpaper of
// Niri, Margo and LeftWM. `set` rewrites only the `name` string literal there,
// the same anchored one-word rewrite `theme set` and `app set` perform.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};

/// The image library, relative to $HOME (lib/wallpaper.nix `dir`, injected
/// by Nix so the two can never disagree).
pub const LIBRARY: &str = env!("CYCLORAMA_LIBRARY");
/// The default Bravais checkout (`theme` and `app` use the same path).
pub const CHECKOUT: &str = env!("CYCLORAMA_CHECKOUT");

/// Image extensions the library lists and `image` can decode (jpeg, png and
/// webp are the decoders compiled in; see Cargo.toml).
pub const EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

pub fn home() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .context("HOME is not set")
}

/// The image library: `dir` from the checkout's lib/wallpaper.nix when it is
/// readable (so `set` and the login lines agree), else the built-in one.
pub fn library_dir(repo: &Path) -> Result<PathBuf> {
    let dir = std::fs::read_to_string(wallpaper_nix(repo))
        .ok()
        .and_then(|t| nix_string(&t, "dir"))
        .filter(|d| !d.is_empty() && !d.starts_with('/') && !d.split('/').any(|c| c == ".."))
        .unwrap_or_else(|| LIBRARY.to_owned());
    Ok(home()?.join(dir))
}

/// `--repo`, then `BRAVAIS_CHECKOUT`, then the built-in default.
pub fn checkout(flag: Option<&Path>) -> PathBuf {
    flag.map(Path::to_path_buf)
        .or_else(|| {
            std::env::var_os("BRAVAIS_CHECKOUT")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| PathBuf::from(CHECKOUT))
}

pub fn wallpaper_nix(repo: &Path) -> PathBuf {
    repo.join("lib/wallpaper.nix")
}

/// The string literal bound to `key` on a line of the form `key = "...";`.
pub fn nix_string(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix(key)?.trim_start();
        let rest = rest.strip_prefix('=')?.trim_start().strip_prefix('"')?;
        let end = rest.find('"')?;
        let tail = rest.get(end + 1..)?.trim_start();
        tail.starts_with(';')
            .then(|| rest.get(..end).map(str::to_owned))?
    })
}

/// Replace the literal bound to `name` and nothing else. `None` when the
/// file has no such line (it was edited by hand into another shape).
pub fn rewrite_name(text: &str, new: &str) -> Option<String> {
    let mut done = false;
    let mut out = String::with_capacity(text.len() + new.len());
    for line in text.split_inclusive('\n') {
        if !done && nix_string(line, "name").is_some() {
            let indent = &line[..line.len() - line.trim_start().len()];
            let eol = if line.ends_with('\n') { "\n" } else { "" };
            out.push_str(indent);
            out.push_str("name = \"");
            out.push_str(new);
            out.push_str("\";");
            out.push_str(eol);
            done = true;
        } else {
            out.push_str(line);
        }
    }
    done.then_some(out)
}

/// The image `lib/wallpaper.nix` names, as an absolute path.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Configured {
    /// The `name` literal: a file in the library.
    pub name: String,
    pub path: PathBuf,
    pub exists: bool,
}

pub fn configured(repo: &Path) -> Result<Configured> {
    let file = wallpaper_nix(repo);
    let text = std::fs::read_to_string(&file)
        .with_context(|| format!("cannot read {}", file.display()))?;
    let Some(name) = nix_string(&text, "name") else {
        bail!("{} has no `name = \"...\";` line", file.display());
    };
    let path = library_dir(repo)?.join(&name);
    let exists = path.is_file();
    Ok(Configured { name, path, exists })
}

/// A file name Nix can hold in a plain string and every desktop's config can
/// hold unescaped: no path separator, no quote, backslash, `$` (Nix
/// interpolation) or control character.
pub fn check_name(name: &str) -> Result<()> {
    if name.is_empty() || name.starts_with('.') {
        bail!("'{name}' is not a usable image file name");
    }
    if let Some(c) = name
        .chars()
        .find(|c| c.is_control() || matches!(c, '/' | '"' | '\\' | '$' | '`'))
    {
        bail!(
            "the file name '{name}' contains {c:?}, which Cyclorama cannot store safely; rename the file first"
        );
    }
    Ok(())
}

/// Write `contents` to `path` through a temporary file in the same
/// directory, so a reader never sees half a file.
pub fn atomic_write(path: &Path, contents: &str) -> Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};

    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = path.parent().context("path has no parent directory")?;
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let name = path.file_name().context("path has no file name")?;
    // The original's mode (Plasma's appletsrc is 0600), set at creation so
    // the content is never readable under a looser mode, even briefly.
    let mode = std::fs::metadata(path).map_or(0o644, |m| m.permissions().mode() & 0o7777);
    // A name unique to this process and call; `create_new` refuses an
    // existing file or symlink, so two runs never share a staging file.
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dir.join(format!(
        ".{}.cyc-{}-{seq}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&tmp)
        .and_then(|mut f| {
            f.write_all(contents.as_bytes())?;
            f.sync_all()
        })
        .with_context(|| format!("cannot write {}", tmp.display()))
        .and_then(|()| {
            std::fs::rename(&tmp, path)
                .with_context(|| format!("cannot replace {}", path.display()))
        });
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    const NIX: &str = "# header naming name = \"x\" in prose\n{\n  dir = \"Pictures/Wallpapers/Steelbore\";\n  name = \"old.jpeg\";\n  file = \"${dir}/${name}\";\n}\n";

    #[test]
    fn reads_the_bindings() {
        assert_eq!(nix_string(NIX, "name").as_deref(), Some("old.jpeg"));
        assert_eq!(
            nix_string(NIX, "dir").as_deref(),
            Some("Pictures/Wallpapers/Steelbore")
        );
    }

    #[test]
    fn rewrites_only_the_name_literal() {
        let out = rewrite_name(NIX, "new.png");
        let expected = NIX.replace("name = \"old.jpeg\";", "name = \"new.png\";");
        assert_eq!(out.as_deref(), Some(expected.as_str()));
        assert!(rewrite_name("{ file = \"a\"; }\n", "b").is_none());
    }

    #[test]
    fn atomic_write_keeps_the_mode() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("cyc-mode-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let f = dir.join("rc");
        std::fs::write(&f, "old").expect("write");
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).expect("chmod");
        atomic_write(&f, "new").expect("atomic write");
        let mode = std::fs::metadata(&f).expect("stat").permissions().mode() & 0o777;
        assert_eq!(
            (std::fs::read_to_string(&f).ok().as_deref(), mode),
            (Some("new"), 0o600)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_unsafe_names() {
        assert!(check_name("Gemini_Generated_Image_ee47.jpeg").is_ok());
        assert!(check_name("ChatGPT Image Sep 30, 2026.png").is_ok());
        for bad in [
            "",
            ".hidden.png",
            "a/b.png",
            "q\"uote.png",
            "d$ollar.png",
            "nl\n.png",
        ] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
    }
}

// Rust guideline compliant 2026-05-18
