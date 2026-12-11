// SPDX-License-Identifier: GPL-3.0-or-later
//
// Everything the updater asks of the outside world: upstream metadata over
// HTTP, and hashes and builds from the user's own `nix` (never one wrapped
// into this package, for the same reason preflight wraps none).

use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{anyhow, bail, Context as _, Result};

use crate::text::Release;

pub const OS_NAME: &str = match option_env!("STEELBORE_OS_NAME") {
    Some(v) => v,
    None => "Steelbore OS",
};
pub const OS_URL: &str = match option_env!("STEELBORE_OS_URL") {
    Some(v) => v,
    None => "https://Bravais.SpacecraftSoftware.org/",
};

/// Whole-request limit. Every call fetches metadata (a release list, an apt
/// index, a HEAD); a minute is ample for those and bounds a hung server.
const HTTP_TIMEOUT: Duration = Duration::from_mins(1);

/// Largest body read into memory. Debian's `Packages` index for a whole
/// repository is the biggest thing fetched, well under this.
const MAX_BODY: u64 = 64 * 1024 * 1024;

/// One agent for the whole run, so its connection pool is reused: a full run
/// makes some twenty requests to api.github.com, thirteen back to back.
fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(HTTP_TIMEOUT))
            .user_agent(format!(
                "update-vendored/{} ({OS_NAME}; {OS_URL})",
                env!("CARGO_PKG_VERSION")
            ))
            .build()
            .into()
    })
}

/// `$GITHUB_TOKEN`, when set and not empty.
fn github_token() -> Option<String> {
    std::env::var("GITHUB_TOKEN").ok().filter(|t| !t.is_empty())
}

/// A `nix` command. `nix` reads no `GITHUB_TOKEN`, so when one is set it is
/// handed over as an `extra-access-tokens` line appended to `NIX_CONFIG`, for
/// the `github:` references (`nix flake prefetch`, `nixpkgs#dpkg`) to count
/// against the authenticated limit too.
fn nix() -> Command {
    let mut cmd = Command::new("nix");
    if let Some(token) = github_token() {
        let line = format!("extra-access-tokens = github.com={token}");
        let config = match std::env::var("NIX_CONFIG") {
            Ok(prior) if !prior.trim().is_empty() => format!("{prior}\n{line}"),
            _ => line,
        };
        cmd.env("NIX_CONFIG", config);
    }
    cmd
}

/// GET `url`. GitHub API calls carry `$GITHUB_TOKEN` when it is set: the
/// anonymous limit is 60 requests an hour, which a full run with Artcraft's
/// thirteen repositories comes close to.
fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>> {
    let mut req = agent().get(url);
    if url.starts_with("https://api.github.com/") {
        req = req.header("Accept", "application/vnd.github+json");
        if let Some(token) = github_token() {
            req = req.header("Authorization", format!("Bearer {token}"));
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
        .limit(MAX_BODY)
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

/// A command as it is shown in an error: program and arguments only.
/// `Command`'s own `Debug` also prints every variable set on it, which here
/// includes the GitHub token in `NIX_CONFIG`.
fn shown(cmd: &Command) -> String {
    std::iter::once(cmd.get_program())
        .chain(cmd.get_args())
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Run a command for its stdout; its stderr goes to ours, as the script's
/// did, so a slow download shows Nix's own progress.
fn capture(cmd: &mut Command) -> Result<String> {
    let shown = shown(cmd);
    let out = cmd
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .with_context(|| format!("running {shown}"))?;
    if !out.status.success() {
        bail!("{shown} failed ({})", out.status);
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn prefetch_file(url: &str) -> Result<serde_json::Value> {
    let out = capture(nix().args(["store", "prefetch-file", "--json", url]))?;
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
    let out = capture(nix().args([
        "flake",
        "prefetch",
        "--json",
        &format!("github:{repo}/{tag}"),
    ]))?;
    field(&serde_json::from_str(&out)?, "hash")
}

pub fn hex_to_sri(hex: &str) -> Result<String> {
    Ok(capture(nix().args([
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
    Ok(capture(nix().args([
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
    nix()
        .args(["build", "--no-link", &format!(".#{attr}")])
        .stdin(Stdio::null())
        .stdout(Stdio::from(std::io::stderr()))
        .status()
        .is_ok_and(|s| s.success())
}

/// [`build`] with its output captured, for reading a `got:` hash back out
/// of a deliberately failing build.
pub fn build_captured(attr: &str) -> String {
    nix()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shown_command_never_carries_its_environment() {
        let mut cmd = Command::new("nix");
        cmd.args(["flake", "prefetch"])
            .env("NIX_CONFIG", "extra-access-tokens = github.com=secret");
        let s = shown(&cmd);
        assert_eq!(s, "nix flake prefetch");
        assert!(!s.contains("secret"));
    }
}
