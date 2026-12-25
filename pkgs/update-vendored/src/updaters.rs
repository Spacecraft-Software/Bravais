// SPDX-License-Identifier: GPL-3.0-or-later
//
// One updater per vendored package. Each reads its upstream source of truth,
// compares it with the pin, and — unless `--check` — rewrites the pin and
// builds the result. Ported from pkgs/update-vendored.nu (2026-12-11), whose
// comments on each upstream's quirks are kept next to the code they explain.

use std::time::Instant;

use anyhow::{bail, Result};
use regex::Regex;
use serde::Serialize;

use crate::io;
use crate::text::{self, Swap};

/// The packages, in the order a full run takes them.
pub const PACKAGES: [&str; 20] = [
    "claude-desktop",
    "chrome-remote-desktop",
    "ollama",
    "goose-desktop",
    "opencode-desktop",
    "github-copilot-app",
    "adguardvpn-cli",
    "browseros",
    "obscura",
    "codex-desktop",
    "coderabbit-cli",
    "artcraft",
    "grok-build",
    "rmpd",
    "freemux",
    "herdr-app",
    "herdr-core",
    "lap",
    "lightningview",
    "pic",
];

/// One row of the summary.
#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub package: String,
    pub current: String,
    pub latest: String,
    pub action: String,
    /// The pin file this package lives in.
    pub file: String,
    /// Whether this run left that file modified.
    #[serde(skip)]
    pub changed: bool,
}

impl Row {
    fn new(package: &str, file: &str, current: &str, latest: &str, action: &str) -> Self {
        Self {
            package: package.to_owned(),
            current: current.to_owned(),
            latest: latest.to_owned(),
            action: action.to_owned(),
            file: file.to_owned(),
            changed: false,
        }
    }

    fn changed(mut self) -> Self {
        self.changed = true;
        self
    }

    /// A package that could not be checked at all.
    pub fn error(package: &str, err: &anyhow::Error) -> Self {
        Self::new(package, "", "?", "?", &format!("error: {err:#}"))
    }

    pub fn needs_attention(&self) -> bool {
        self.action.starts_with("build failed") || self.action.starts_with("error:")
    }
}

/// What the run was asked to do.
#[derive(Debug, Clone, Copy)]
pub struct Mode {
    /// Report only, change nothing.
    pub check: bool,
    /// Leave a bump whose build fails in the tree, to fix by hand.
    pub keep_failed: bool,
}

/// Run one package's updater.
pub fn run(package: &str, mode: Mode) -> Result<Row> {
    match package {
        "claude-desktop" => up_claude(mode),
        "chrome-remote-desktop" => up_crd(mode),
        "codex-desktop" => up_codex(mode),
        "coderabbit-cli" => up_coderabbit(mode),
        "ollama" => up_github(mode, "ollama", "ollama/ollama", "^v[0-9]", "", |v| {
            format!("https://github.com/ollama/ollama/releases/download/v{v}/ollama-linux-amd64.tar.zst")
        }),
        // block/goose was transferred to aaif-goose/goose; the old URLs still
        // redirect, but query the canonical org so this keeps working when
        // they stop.
        "goose-desktop" => up_github(
            mode,
            "goose-desktop",
            "aaif-goose/goose",
            "^v[0-9]",
            "",
            |v| {
                format!("https://github.com/aaif-goose/goose/releases/download/v{v}/goose_{v}_amd64.deb")
            },
        ),
        "opencode-desktop" => up_github(
            mode,
            "opencode-desktop",
            "anomalyco/opencode",
            "^v[0-9]",
            "",
            |v| {
                format!("https://github.com/anomalyco/opencode/releases/download/v{v}/opencode-desktop-linux-amd64.deb")
            },
        ),
        "github-copilot-app" => up_github(
            mode,
            "github-copilot-app",
            "github/app",
            "^v[0-9]",
            "",
            |v| {
                format!("https://github.com/github/app/releases/download/v{v}/GitHub-Copilot-linux-x64.deb")
            },
        ),
        // Tags are "v1.7.12-release" but the version string is "1.7.12", so
        // the suffix is stripped for comparison and re-added in the URL.
        "adguardvpn-cli" => up_github(
            mode,
            "adguardvpn-cli",
            "AdguardTeam/AdGuardVPNCLI",
            "^v[0-9].*-release$",
            "-release",
            |v| {
                format!("https://github.com/AdguardTeam/AdGuardVPNCLI/releases/download/v{v}-release/adguardvpn-cli-{v}-linux-x86_64.tar.gz")
            },
        ),
        "browseros" => up_browseros(mode),
        // Source-built, two hashes, no release asset — see up_obscura.
        "obscura" => up_obscura(mode),
        // Thirteen apps in one pin file — see up_artcraft.
        "artcraft" => up_artcraft(mode),
        "grok-build" => up_grok_build(mode),
        "freemux" => up_github(mode, "freemux", "adam0307a/freemux", r"^v[0-9]+\.[0-9]+\.[0-9]+$", "", |v| {
            format!("https://github.com/adam0307a/freemux/releases/download/v{v}/freemux-v{v}-linux-x86_64-musl.tar.gz")
        }),
        "herdr-app" => up_herdr(mode, "herdr-app", "app"),
        "herdr-core" => up_herdr(mode, "herdr-core", "core"),
        "lap" => up_github(mode, "lap", "julyx10/lap", r"^v[0-9]+\.[0-9]+\.[0-9]+$", "", |v| {
            format!("https://github.com/julyx10/lap/releases/download/v{v}/Lap_{v}_amd64.deb")
        }),
        "lightningview" => up_github(
            mode,
            "lightningview",
            "dividebysandwich/LightningView",
            r"^v[0-9]+\.[0-9]+\.[0-9]+$",
            "",
            |v| format!("https://github.com/dividebysandwich/LightningView/releases/download/v{v}/lightningview_{v}-1_amd64.deb"),
        ),
        // Point releases carry a fourth number (v1.0.7.1).
        "pic" => up_github(mode, "pic", "froggy744/PIC", r"^v[0-9]+(\.[0-9]+){2,3}$", "", |v| {
            format!("https://github.com/froggy744/PIC/releases/download/v{v}/pic-rs_{v}-1_amd64.deb")
        }),
        // Tags carry no `v`. The whole tag must be a plain version: it is
        // written into a Nix string.
        "rmpd" => up_github(mode, "rmpd", "M0Rf30/rmpd", r"^[0-9]+\.[0-9]+\.[0-9]+$", "", |v| {
            format!("https://github.com/M0Rf30/rmpd/releases/download/{v}/rmpd-{v}-x86_64-unknown-linux-gnu.tar.gz")
        }),
        other => bail!("unknown package {other}"),
    }
}

/// Put a pin file back as it was before this run touched it, unless
/// `--keep-failed` asked to keep the broken bump. The table's action.
fn undo_failed(file: &str, original: &str, mode: Mode) -> (String, bool) {
    if mode.keep_failed {
        ("build failed".to_owned(), true)
    } else {
        revert(file, original, "build failed")
    }
}

/// Write `original` back over `file`. The action to report and whether the
/// file is still modified: a revert that fails leaves the broken bump on
/// disk, so it must be named as changed, never reported as undone.
fn revert(file: &str, original: &str, what: &str) -> (String, bool) {
    match std::fs::write(file, original) {
        Ok(()) => (format!("{what} (reverted)"), false),
        Err(e) => (
            format!("{what}; REVERT FAILED ({e}) — see `git diff`"),
            true,
        ),
    }
}

/// Seconds since `t0`, as the script printed them.
fn took(t0: Instant) -> String {
    format!("{:.0} sec", t0.elapsed().as_secs_f64())
}

/// Shared driver: compare, optionally rewrite (the swaps, and the hashes in
/// them, are computed only when an update is real), optionally build a flake
/// attribute.
fn update_one(
    mode: Mode,
    package: &str,
    file: &str,
    current: &str,
    latest: &str,
    swaps: impl FnOnce() -> Result<Vec<Swap>>,
    attr: Option<&str>,
) -> Result<Row> {
    if latest == current {
        return Ok(Row::new(package, file, current, latest, "up to date"));
    }
    if mode.check {
        return Ok(Row::new(package, file, current, latest, "update available"));
    }
    let original = text::read(file)?;
    text::rewrite(file, &swaps()?)?;
    let Some(attr) = attr else {
        return Ok(Row::new(package, file, current, latest, "updated").changed());
    };
    eprintln!("building .#{attr} …");
    // A failed build must NOT abort the run: before 2026-08-04 one broken
    // package (claude-desktop renaming its .desktop entry) silently skipped
    // every package after it. Record the failure and carry on.
    //
    // The rewrite above has already landed. By default it is reverted: left
    // in place, a broken bump is built again by the system rebuild that
    // follows (preflight --update-vendored), which then fails hours later on
    // a package that was known to be broken (2026-12-11, grok-build 3.34.8).
    // `build failed (reverted)` keeps the pin where it was and names the
    // package. --keep-failed leaves the rewrite in place instead, as the
    // starting point for fixing the packaging by hand: `build failed` then
    // means "file modified, needs work" — see `git diff`.
    let t0 = Instant::now();
    if !io::build(attr) {
        let (action, kept) = undo_failed(file, &original, mode);
        eprintln!("[WARN] failed .#{attr} ({}); {action}", took(t0));
        let row = Row::new(package, file, current, latest, &action);
        return Ok(if kept { row.changed() } else { row });
    }
    eprintln!("[OK] built .#{attr} -> {latest} ({})", took(t0));
    Ok(Row::new(package, file, current, latest, "updated").changed())
}

/// The `version = "…"` and `hash = "sha256-…"` swaps nearly every package
/// pins.
fn version_and_hash(file: &str, current: &str, latest: &str, sri: &str) -> Result<Vec<Swap>> {
    Ok(vec![
        Swap::new(
            format!("version = \"{current}\";"),
            format!("version = \"{latest}\";"),
        ),
        Swap::new(
            text::extract_file(file, r#"hash = "(?<x>sha256-[^"]+)""#)?,
            sri,
        ),
    ])
}

fn current_version(file: &str) -> Result<String> {
    text::extract_file(file, r#"version = "(?<x>[^"]+)""#)
}

/// Newest non-prerelease tag of `repo` matching `pattern`, among its newest 30.
fn github_latest(repo: &str, pattern: &str) -> Result<String> {
    text::newest_tag(&io::releases(repo, 30, 1)?, repo, pattern)
}

/// Herdr publishes one JSON manifest per component, naming the latest version
/// and each target's checksum, so nothing is downloaded to learn either.
fn up_herdr(mode: Mode, package: &str, component: &str) -> Result<Row> {
    let file = format!("pkgs/{package}/package.nix");
    let cur = current_version(&file)?;
    let manifest = io::text(&format!("https://releases.herdr.dev/{component}/latest.json"))?;
    let (latest, sha) = text::herdr_latest(&manifest, "linux-x86_64")?;
    update_one(
        mode,
        package,
        &file,
        &cur,
        &latest,
        || version_and_hash(&file, &cur, &latest, &io::hex_to_sri(&sha)?),
        Some(package),
    )
}

fn up_claude(mode: Mode) -> Result<Row> {
    let file = "pkgs/claude-desktop/package.nix";
    let cur = current_version(file)?;
    let (latest, sha) = text::apt_latest(
        &io::text("https://downloads.claude.ai/claude-desktop/apt/stable/dists/stable/main/binary-amd64/Packages")?,
        "claude-desktop",
    )?;
    update_one(
        mode,
        "claude-desktop",
        file,
        &cur,
        &latest,
        || version_and_hash(file, &cur, &latest, &io::hex_to_sri(&sha)?),
        Some("claude-desktop"),
    )
}

/// `OpenAI` publishes no release API and no versioned URL — only `latest` — and
/// the version string lives inside the .deb's control file. So "what is the
/// latest version?" cannot be answered without downloading ~400 MB, far too
/// expensive for the monthly `--check` nag. The blob `ETag` changes on every
/// upload, so a HEAD request answers "has anything been published?" for free.
/// Only when it differs is the download paid for, and only then can the new
/// version be read out of the control file.
fn up_codex(mode: Mode) -> Result<Row> {
    let package = "codex-desktop";
    let file = "pkgs/codex-desktop/package.nix";
    let url = "https://persistent.oaistatic.com/codex-app-prod/linux/deb/latest/chatgpt_amd64.deb";
    let cur = current_version(file)?;
    let cur_etag = text::extract_file(file, r#"upstreamETag = "(?<x>[^"]+)""#)?;
    let Ok(etag) = io::etag(url) else {
        return Ok(Row::new(
            package,
            file,
            &cur,
            "unknown",
            "error: HEAD failed",
        ));
    };
    if etag == cur_etag {
        return Ok(Row::new(package, file, &cur, &cur, "up to date"));
    }
    if mode.check {
        return Ok(Row::new(
            package,
            file,
            &cur,
            "new build",
            "update available",
        ));
    }
    let (sri, store) = io::prefetch_with_path(url)?;
    let ver = io::deb_version(&store)?;
    // The ETag moved, so the bytes did: a re-upload under the same control
    // `Version` still needs its new hash and ETag written, or the pin keeps a
    // hash the URL no longer serves and every run downloads 400 MB again.
    // update_one skips equal versions, so name the re-upload as a change.
    let latest = if ver == cur {
        format!("{ver} (re-upload)")
    } else {
        ver.clone()
    };
    update_one(
        mode,
        package,
        file,
        &cur,
        &latest,
        || {
            let mut swaps = version_and_hash(file, &cur, &ver, &sri)?;
            swaps.push(Swap::new(
                format!("upstreamETag = \"{cur_etag}\";"),
                format!("upstreamETag = \"{etag}\";"),
            ));
            Ok(swaps)
        },
        Some(package),
    )
}

fn up_crd(mode: Mode) -> Result<Row> {
    let file = "pkgs/chrome-remote-desktop/package.nix";
    let cur = current_version(file)?;
    let (latest, sha) = text::apt_latest(
        &io::text("https://dl.google.com/linux/chrome-remote-desktop/deb/dists/stable/main/binary-amd64/Packages")?,
        "chrome-remote-desktop",
    )?;
    update_one(
        mode,
        "chrome-remote-desktop",
        file,
        &cur,
        &latest,
        || {
            Ok(vec![
                Swap::new(
                    format!("version = \"{cur}\";"),
                    format!("version = \"{latest}\";"),
                ),
                Swap::new(
                    text::extract_file(file, r#"sha256 = "(?<x>[0-9a-f]{64})""#)?,
                    &sha,
                ),
            ])
        },
        Some("chrome-remote-desktop"),
    )
}

/// Every GitHub-release package here pins the same two strings — `version`
/// and an SRI `hash` — inside `pkgs/<name>/package.nix`, and is the flake
/// attribute <name>. A bump differs only in the repo and the asset URL.
/// `tag_pattern` / `strip_suffix` exist for repos whose tags carry decoration
/// the version string does not (`AdGuardVPNCLI` tags `v1.7.12-release`).
fn up_github(
    mode: Mode,
    package: &str,
    repo: &str,
    tag_pattern: &str,
    strip_suffix: &str,
    asset: impl Fn(&str) -> String,
) -> Result<Row> {
    let file = format!("pkgs/{package}/package.nix");
    let cur = current_version(&file)?;
    let tag = github_latest(repo, tag_pattern)?;
    let latest = tag.strip_suffix(strip_suffix).unwrap_or(&tag).to_owned();
    update_one(
        mode,
        package,
        &file,
        &cur,
        &latest,
        || version_and_hash(&file, &cur, &latest, &io::prefetch_sri(&asset(&latest))?),
        Some(package),
    )
}

/// obscura is the only entry built FROM SOURCE, and it pins two hashes rather
/// than one, neither of which `up_github` can produce:
///
/// - `src`: a fetchFromGitHub hash over the UNPACKED tree, so there is no
///   release asset to prefetch (see `io::prefetch_github_tree`).
/// - `cargoHash`: the vendored dependency tree, which does not exist until
///   cargo has resolved the lock. The only way to learn it is to build against
///   a deliberately wrong hash and read the `got:` line back.
///
/// Hence two phases: rewrite version + src, then discover cargoHash. The src
/// hash matches the plain `hash = "…"` pattern and cargoHash its own; they
/// never collide, because `cargoHash = "` contains `Hash`, not `hash`.
///
/// The v8 pin in `pkgs/obscura/librusty_v8.nix` is deliberately NOT touched: it
/// tracks Obscura's `deno_core` dependency, not its release, and changes far
/// more rarely. If a bump fails to link, check that pin against the new lock.
fn up_obscura(mode: Mode) -> Result<Row> {
    let package = "obscura";
    let file = "pkgs/obscura/package.nix";
    let repo = "h4ckf0r0day/obscura";
    let cur = current_version(file)?;
    let latest = github_latest(repo, "^v[0-9]")?;
    // Both phases rewrite the file; a failure after either puts it back.
    let original = text::read(file)?;

    // No build attr here: cargoHash is still the PREVIOUS release's, so a
    // build would fail on that rather than on anything real.
    let staged = update_one(
        mode,
        package,
        file,
        &cur,
        &latest,
        || {
            version_and_hash(
                file,
                &cur,
                &latest,
                &io::prefetch_github_tree(repo, &format!("v{latest}"))?,
            )
        },
        None,
    )?;
    if staged.action != "updated" {
        return Ok(staged);
    }

    // Phase two. Poison cargoHash so the next build is guaranteed to report
    // the correct value rather than succeed against a stale one.
    // The version and source hash are already rewritten, so from here an
    // error must put the file back too, not just leave the run.
    let undo = |err: &anyhow::Error| {
        let what = format!("error: {err:#}");
        let (action, kept) = if mode.keep_failed {
            (format!("{what} — see `git diff`"), true)
        } else {
            revert(file, &original, &what)
        };
        let row = Row::new(package, file, &cur, &latest, &action);
        if kept {
            row.changed()
        } else {
            row
        }
    };
    let fake = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    let poison = text::extract_file(file, r#"cargoHash = "(?<x>sha256-[^"]+)""#)
        .and_then(|old| text::rewrite(file, &[Swap::new(old, fake)]));
    if let Err(e) = poison {
        return Ok(undo(&e));
    }
    eprintln!("resolving obscura cargoHash …");
    let probe = io::build_captured(package);
    let got = Regex::new(r"got:\s+(sha256-[A-Za-z0-9+/=]+)")?
        .captures(&probe)
        .map(|c| c[1].to_owned());
    let Some(got) = got else {
        let row = if mode.keep_failed {
            Row::new(
                package,
                file,
                &cur,
                &latest,
                "error: no cargoHash reported — cargoHash left poisoned, see `git diff`",
            )
            .changed()
        } else {
            let (action, kept) = revert(file, &original, "error: no cargoHash reported");
            let row = Row::new(package, file, &cur, &latest, &action);
            if kept {
                row.changed()
            } else {
                row
            }
        };
        return Ok(row);
    };
    if let Err(e) = text::rewrite(file, &[Swap::new(fake, got)]) {
        return Ok(undo(&e));
    }

    // Now a real build, on the same terms as every other package.
    eprintln!("building .#obscura …");
    let t0 = Instant::now();
    if !io::build(package) {
        let (action, kept) = undo_failed(file, &original, mode);
        eprintln!("[WARN] failed .#obscura ({}); {action}", took(t0));
        let row = Row::new(package, file, &cur, &latest, &action);
        return Ok(if kept { row.changed() } else { row });
    }
    eprintln!("[OK] built .#obscura -> {latest} ({})", took(t0));
    Ok(Row::new(package, file, &cur, &latest, "updated").changed())
}

/// The browser ships as "`BrowserOS` neo" under `browserclaw/v…` tags since
/// 2026-10, in a repo that also releases agent-server, claw-server, ext-* and
/// claw-onboard — far more often than the browser, so its newest release can
/// sit several pages back. A tag can carry a newer maintenance build than its
/// own name, and a build can be re-cut under a new tag, so the version comes
/// from the AppImage's file name, the tag is pinned beside it, and the pair is
/// what decides whether to update.
fn up_browseros(mode: Mode) -> Result<Row> {
    let package = "browseros";
    let file = "modules/packages/browsers.nix";
    let repo = "browseros-ai/BrowserOS";
    let cur = text::extract_file(file, r#"browserosVersion = "(?<x>[^"]+)""#)?;
    let cur_tag = text::extract_file(file, r#"browserosTag = "(?<x>[^"]+)""#)?;
    let asset = Regex::new(r"^BrowserOS_neo_v([0-9][0-9.]*)_x64\.AppImage$")?;
    // Walk the release list a page at a time, newest first, and stop at the
    // first page holding a browser build: everything older is older. Capped
    // so a renamed asset costs ten API calls, not the whole history.
    let max_pages = 10;
    let mut builds: Vec<(String, String)> = Vec::new();
    let mut exhausted = false;
    for page in 1..=max_pages {
        let releases = io::releases(repo, 100, page)?;
        if releases.is_empty() {
            exhausted = true;
            break;
        }
        for r in releases.iter().filter(|r| !r.prerelease && !r.draft) {
            for a in &r.assets {
                if let Some(c) = asset.captures(&a.name) {
                    builds.push((c[1].to_owned(), r.tag_name.clone()));
                }
            }
        }
        if !builds.is_empty() {
            break;
        }
    }
    // Newest version; among equal versions the newest release (the latest
    // re-cut), which the API lists first.
    let mut newest: Option<&(String, String)> = None;
    for b in &builds {
        if newest.is_none_or(|n| text::version_key(&b.0) > text::version_key(&n.0)) {
            newest = Some(b);
        }
    }
    let Some((latest, tag)) = newest.cloned() else {
        let scope = if exhausted {
            "in any release".to_owned()
        } else {
            format!("in the newest {} releases", max_pages * 100)
        };
        bail!("no BrowserOS_neo_v<version>_x64.AppImage {scope} of {repo} -- either the asset name changed again or the browser has not released in that window");
    };
    // Version AND tag: a re-cut of the same build under a new tag is an update.
    let row = update_one(
        mode,
        package,
        file,
        &format!("{cur}@{cur_tag}"),
        &format!("{latest}@{tag}"),
        || {
            Ok(vec![
                Swap::new(
                    format!("browserosVersion = \"{cur}\";"),
                    format!("browserosVersion = \"{latest}\";"),
                ),
                Swap::new(
                    format!("browserosTag = \"{cur_tag}\";"),
                    format!("browserosTag = \"{tag}\";"),
                ),
                Swap::new(
                    text::extract_file(file, r#"hash = "(?<x>sha256-[^"]+)""#)?,
                    io::prefetch_sri(&format!(
                        "https://github.com/{repo}/releases/download/{tag}/BrowserOS_neo_v{latest}_x64.AppImage"
                    ))?,
                ),
            ])
        },
        None,
    )?;
    if row.action == "updated" {
        // Not a flake package: the AppImage was prefetch-verified above; the
        // wrapType2 derivation is exercised by the next system build.
        eprintln!("browseros: updated (built at next rebuild — not a flake package)");
    }
    Ok(row)
}

/// `CodeRabbit` publishes no GitHub releases; its site names the newest version
/// in a one-line VERSION file and serves each release under a versioned path.
fn up_coderabbit(mode: Mode) -> Result<Row> {
    let file = "pkgs/coderabbit-cli/package.nix";
    let base = "https://cli.coderabbit.ai/releases";
    let cur = current_version(file)?;
    let latest = io::text(&format!("{base}/latest/VERSION"))?
        .trim()
        .to_owned();
    update_one(
        mode,
        "coderabbit-cli",
        file,
        &cur,
        &latest,
        || {
            version_and_hash(
                file,
                &cur,
                &latest,
                &io::prefetch_sri(&format!("{base}/{latest}/coderabbit-linux-x64.zip"))?,
            )
        },
        Some("coderabbit-cli"),
    )
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CursorRelease {
    version: String,
    commit_sha: String,
    deb_url: String,
}

/// Grok Build (formerly Cursor): Cursor's download API names the current
/// stable version, its build commit and the .deb URL. The commit is part of
/// the URL and not derivable from the version, so it is pinned and rewritten
/// too.
fn up_grok_build(mode: Mode) -> Result<Row> {
    let file = "pkgs/grok-build/package.nix";
    let meta: CursorRelease =
        io::json("https://api2.cursor.sh/updates/api/download/stable/linux-x64/cursor")?;
    let cur = current_version(file)?;
    update_one(
        mode,
        "grok-build",
        file,
        &cur,
        &meta.version,
        || {
            let commit = text::extract_file(file, r#"commit = "(?<x>[0-9a-f]+)""#)?;
            let mut swaps = vec![Swap::new(
                format!("commit = \"{commit}\";"),
                format!("commit = \"{}\";", meta.commit_sha),
            )];
            swaps.splice(
                0..0,
                version_and_hash(file, &cur, &meta.version, &io::prefetch_sri(&meta.deb_url)?)?,
            );
            Ok(swaps)
        },
        Some("grok-build"),
    )
}

/// The Artcraft suite (storytold): thirteen apps, one GitHub repo each, each
/// versioned on its own cadence, all pinned in one file. `up_github` cannot
/// drive it — it reads only the first `version =` — so every entry is parsed
/// and rewritten by its app name. The suite reports as ONE summary row; its
/// `latest` column names what moved.
///
/// No build attr: the bundles are not a flake package. The prefetch has
/// already downloaded and hashed each new asset, and the next system build
/// installs it (nix-flatpak reinstalls an app whose bundle hash changed).
fn up_artcraft(mode: Mode) -> Result<Row> {
    let package = "artcraft";
    let file = "pkgs/artcraft/sources.nix";
    let pins = text::artcraft_pins(&text::read(file)?);
    if pins.is_empty() {
        bail!("no pins parsed from {file} — layout changed?");
    }
    let mut stale = Vec::new();
    for p in &pins {
        let latest = github_latest(&format!("storytold/{}", p.app), "^v[0-9]")?;
        if latest != p.version {
            stale.push((p, latest));
        }
    }
    let current = format!("{} apps", pins.len());
    if stale.is_empty() {
        return Ok(Row::new(package, file, &current, &current, "up to date"));
    }
    // One app per line: thirteen names on one line made the summary table
    // wide enough to squeeze the action column down to a letter per row.
    let moved = stale
        .iter()
        .map(|(p, v)| format!("{} {v}", p.app))
        .collect::<Vec<_>>()
        .join("\n");
    if mode.check {
        return Ok(Row::new(
            package,
            file,
            &current,
            &moved,
            "update available",
        ));
    }
    let mut swaps = Vec::new();
    for (p, v) in &stale {
        let url = format!(
            "https://github.com/storytold/{app}/releases/download/v{v}/{app}-{v}-linux-x86_64.flatpak",
            app = p.app
        );
        swaps.push(Swap::new(
            text::artcraft_entry(&p.app, &p.version, &p.hash),
            text::artcraft_entry(&p.app, v, &io::prefetch_sri(&url)?),
        ));
    }
    text::rewrite(file, &swaps)?;
    eprintln!("artcraft: updated (installed at next rebuild — not a flake package)");
    Ok(Row::new(package, file, &current, &moved, "updated").changed())
}
