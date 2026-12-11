// SPDX-License-Identifier: GPL-3.0-or-later
//
// Everything the updater asks of the outside world: upstream metadata over
// HTTP, and hashes and builds from the user's own `nix` (never one wrapped
// into this package, for the same reason preflight wraps none).

use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{anyhow, bail, Context as _, Result};

use crate::text::Release;

const OS_NAME: &str = match option_env!("STEELBORE_OS_NAME") {
    Some(v) => v,
    None => "Steelbore OS",
};
const OS_URL: &str = match option_env!("STEELBORE_OS_URL") {
    Some(v) => v,
    None => "https://Bravais.SpacecraftSoftware.org/",
};

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(format!("update-vendored/0.1 ({OS_NAME}; {OS_URL})"))
        .build()
        .into()
}

/// GET `url`. GitHub API calls carry `$GITHUB_TOKEN` when it is set: the
/// anonymous limit is 60 requests an hour, which a full run with Artcraft's
/// thirteen repositories comes close to.
fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>> {
    let mut req = agent().get(url);
    if url.starts_with("https://api.github.com/") {
        req = req.header("Accept", "application/vnd.github+json");
        if let Ok(token) = std::env::var("GITHUB_TOKEN") {
            if !token.is_empty() {
                req = req.header("Authorization", format!("Bearer {token}"));
            }
        }
    }
    req.call().with_context(|| format!("GET {url}"))
}

/// The body of `url` as text, whatever its Content-Type (`CodeRabbit`'s
/// VERSION switched to text/plain in 2026-11; reading bytes and decoding
/// covers both).
pub fn text(url: &str) -> Result<String> {
    let mut resp = get(url)?;
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_vec()
        .with_context(|| format!("reading {url}"))?;
    String::from_utf8(bytes).with_context(|| format!("{url} is not UTF-8"))
}

/// The body of `url` parsed as JSON.
pub fn json<T: serde::de::DeserializeOwned>(url: &str) -> Result<T> {
    serde_json::from_str(&text(url)?).with_context(|| format!("parsing {url}"))
}

/// One page of a repository's releases, newest first.
pub fn releases(repo: &str, per_page: u32, page: u32) -> Result<Vec<Release>> {
    json(&format!(
        "https://api.github.com/repos/{repo}/releases?per_page={per_page}&page={page}"
    ))
}

/// The `ETag` of `url` from a HEAD request, without its quotes.
pub fn etag(url: &str) -> Result<String> {
    let resp = agent()
        .head(url)
        .call()
        .with_context(|| format!("HEAD {url}"))?;
    let value = resp
        .headers()
        .get("etag")
        .ok_or_else(|| anyhow!("no ETag on {url}"))?
        .to_str()?;
    Ok(value.trim_start_matches("W/").trim_matches('"').to_owned())
}

/// Run a command for its stdout; its stderr goes to ours, as the script's
/// did, so a slow download shows Nix's own progress.
fn capture(cmd: &mut Command) -> Result<String> {
    let out = cmd
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .with_context(|| format!("running {cmd:?}"))?;
    if !out.status.success() {
        bail!("{cmd:?} failed ({})", out.status);
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn prefetch_file(url: &str) -> Result<serde_json::Value> {
    let out = capture(Command::new("nix").args(["store", "prefetch-file", "--json", url]))?;
    Ok(serde_json::from_str(&out)?)
}

fn field(v: &serde_json::Value, key: &str) -> Result<String> {
    v.get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| anyhow!("no {key} in nix's answer"))
}

/// Download `url` into the store and return its SRI hash (sha256-…).
pub fn prefetch_sri(url: &str) -> Result<String> {
    field(&prefetch_file(url)?, "hash")
}

/// Download `url` into the store: `(SRI hash, store path)`.
pub fn prefetch_with_path(url: &str) -> Result<(String, String)> {
    let v = prefetch_file(url)?;
    Ok((field(&v, "hash")?, field(&v, "storePath")?))
}

/// SRI hash of an UNPACKED GitHub tree at `tag` — what fetchFromGitHub pins.
/// Prefetching the tarball is wrong for this: fetchFromGitHub hashes the
/// extracted tree, not the archive, so a file hash never matches.
/// (`nix store prefetch-file` has no --unpack; `nix flake prefetch` does the
/// right thing and does not need the repo to contain a flake.nix.)
pub fn prefetch_github_tree(repo: &str, tag: &str) -> Result<String> {
    let out = capture(Command::new("nix").args([
        "flake",
        "prefetch",
        "--json",
        &format!("github:{repo}/{tag}"),
    ]))?;
    field(&serde_json::from_str(&out)?, "hash")
}

pub fn hex_to_sri(hex: &str) -> Result<String> {
    Ok(capture(Command::new("nix").args([
        "hash",
        "convert",
        "--hash-algo",
        "sha256",
        "--to",
        "sri",
        hex,
    ]))?
    .trim()
    .to_owned())
}

/// The `Version` field of a `.deb` in the store. dpkg-deb comes from nixpkgs
/// rather than the host: this must work on a machine that never installed it.
pub fn deb_version(store_path: &str) -> Result<String> {
    Ok(capture(Command::new("nix").args([
        "run",
        "nixpkgs#dpkg",
        "--",
        "--field",
        store_path,
        "Version",
    ]))?
    .trim()
    .to_owned())
}

/// `nix build --no-link .#<attr>`, its output on our stderr. Whether it built.
pub fn build(attr: &str) -> bool {
    Command::new("nix")
        .args(["build", "--no-link", &format!(".#{attr}")])
        .stdin(Stdio::null())
        .stdout(Stdio::from(std::io::stderr()))
        .status()
        .is_ok_and(|s| s.success())
}

/// [`build`] with its output captured, for reading a `got:` hash back out
/// of a deliberately failing build.
pub fn build_captured(attr: &str) -> String {
    Command::new("nix")
        .args(["build", "--no-link", &format!(".#{attr}")])
        .stdin(Stdio::null())
        .output()
        .map(|o| {
            format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            )
        })
        .unwrap_or_default()
}
