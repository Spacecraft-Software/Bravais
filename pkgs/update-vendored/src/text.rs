// SPDX-License-Identifier: GPL-3.0-or-later
//
// The pure parts of the updater: reading a pin out of a file, rewriting it,
// ordering versions, and picking the newest entry out of an apt index or a
// GitHub release list. No I/O beyond the pin files themselves.

use std::cmp::Ordering;
use std::path::Path;

use anyhow::{anyhow, bail, Context as _, Result};
use regex::Regex;

/// One textual replacement in a pin file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swap {
    pub from: String,
    pub to: String,
}

impl Swap {
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
        }
    }
}

/// First value captured by the `x` group of `pattern` in `text` (the current
/// version or hash).
pub fn extract(text: &str, pattern: &str) -> Result<String> {
    let re = Regex::new(pattern).with_context(|| format!("bad pattern {pattern}"))?;
    re.captures(text)
        .and_then(|c| c.name("x"))
        .map(|m| m.as_str().to_owned())
        .ok_or_else(|| anyhow!("pattern not found: {pattern}"))
}

/// [`extract`] over a file.
pub fn extract_file(file: &str, pattern: &str) -> Result<String> {
    let text = read(file)?;
    extract(&text, pattern).with_context(|| format!("in {file}"))
}

pub fn read(file: &str) -> Result<String> {
    std::fs::read_to_string(file).with_context(|| format!("reading {file}"))
}

/// Apply exact from→to replacements, each to its first occurrence, in order;
/// refuse to change anything if a pattern is missing.
pub fn apply(text: &str, swaps: &[Swap]) -> Result<String> {
    let mut out = text.to_owned();
    for s in swaps {
        if !out.contains(&s.from) {
            bail!("pattern not found: {}", s.from);
        }
        out = out.replacen(&s.from, &s.to, 1);
    }
    Ok(out)
}

/// [`apply`] to a file, written back only when every pattern matched.
pub fn rewrite(file: &str, swaps: &[Swap]) -> Result<()> {
    let text = read(file)?;
    let new = apply(&text, swaps).with_context(|| format!("in {file}"))?;
    std::fs::write(Path::new(file), new).with_context(|| format!("writing {file}"))
}

/// A dotted version as a string that sorts numerically: each part
/// zero-padded to eight places, so 0.52.1.1 sorts after 0.52.1 and 0.100
/// after 0.99. A part longer than eight is kept as it is.
pub fn version_key(v: &str) -> String {
    v.split('.')
        .map(|p| format!("{p:0>8}"))
        .collect::<Vec<_>>()
        .join(".")
}

/// `s` split after its leading run of digits (or of non-digits).
fn split_run(s: &str, digits: bool) -> (&str, &str) {
    let end = s
        .find(|c: char| c.is_ascii_digit() != digits)
        .unwrap_or(s.len());
    s.split_at(end)
}

/// Natural ordering: runs of digits compare as numbers, everything else as
/// text (Nushell's `sort-by -n`, which picked the newest apt stanza).
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        match (a.is_empty(), b.is_empty()) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }
        let da = a.chars().next().is_some_and(|c| c.is_ascii_digit());
        let db = b.chars().next().is_some_and(|c| c.is_ascii_digit());
        let ord = if da && db {
            let ((na, ra), (nb, rb)) = (split_run(a, true), split_run(b, true));
            let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
            let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
            a = ra;
            b = rb;
            o
        } else {
            let ((ta, ra), (tb, rb)) = (split_run(a, false), split_run(b, false));
            a = ra;
            b = rb;
            ta.cmp(tb)
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
}

/// The newest stanza for `package` in a Debian `Packages` index:
/// `(version, sha256 hex)`.
pub fn apt_latest(index: &str, package: &str) -> Result<(String, String)> {
    let wanted = format!("Package: {package}");
    let version = Regex::new(r"(?m)^Version: (.+)$")?;
    let sha = Regex::new(r"(?m)^SHA256: ([0-9a-f]{64})$")?;
    index
        .split("\n\n")
        .filter(|stanza| stanza.lines().any(|l| l == wanted))
        .filter_map(|stanza| {
            Some((
                version.captures(stanza)?[1].trim().to_owned(),
                sha.captures(stanza)?[1].to_owned(),
            ))
        })
        .max_by(|x, y| natural_cmp(&x.0, &y.0))
        .ok_or_else(|| anyhow!("no {package} stanza in the apt index"))
}

/// `(version, sha256 hex)` for `target` in one of Herdr's release manifests.
///
/// The version is written into a Nix string and a URL, so anything but dotted
/// digits is refused.
pub fn herdr_latest(manifest: &str, target: &str) -> Result<(String, String)> {
    let manifest: serde_json::Value = serde_json::from_str(manifest)?;
    let version = manifest["version"]
        .as_str()
        .filter(|v| {
            v.split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        })
        .ok_or_else(|| anyhow!("no plain version in the manifest"))?;
    let sha = manifest["targets"][target]["sha256"]
        .as_str()
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| anyhow!("no {target} checksum in the manifest"))?;
    Ok((version.to_owned(), sha.to_owned()))
}

/// One release from the GitHub API, as far as the updater reads it.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Asset {
    pub name: String,
}

/// The newest non-prerelease, non-draft tag matching `pattern`, without a
/// leading "v". A repo can interleave unrelated product tags, so filter
/// rather than trust `/releases/latest`.
pub fn newest_tag(releases: &[Release], repo: &str, pattern: &str) -> Result<String> {
    let re = Regex::new(pattern)?;
    releases
        .iter()
        .find(|r| !r.prerelease && !r.draft && re.is_match(&r.tag_name))
        .map(|r| {
            r.tag_name
                .strip_prefix('v')
                .unwrap_or(&r.tag_name)
                .to_owned()
        })
        .ok_or_else(|| {
            anyhow!(
                "no release of {repo} among its newest {} has a tag matching {pattern}",
                releases.len()
            )
        })
}

/// One Artcraft pin in `pkgs/artcraft/sources.nix`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtcraftPin {
    pub app: String,
    pub version: String,
    pub hash: String,
}

/// The exact text of one pin as nixfmt lays it out, which `rewrite` swaps.
pub fn artcraft_entry(app: &str, version: &str, hash: &str) -> String {
    format!("  {app} = {{\n    version = \"{version}\";\n    hash = \"{hash}\";\n  }};")
}

/// The three-line stanzas of `sources.nix`, read structurally.
pub fn artcraft_pins(text: &str) -> Vec<ArtcraftPin> {
    let head = Regex::new(r"^  ([a-z]+) = \{").expect("static regex");
    let version = Regex::new(r#"^    version = "([^"]+)";"#).expect("static regex");
    let hash = Regex::new(r#"^    hash = "([^"]+)";"#).expect("static regex");
    let lines: Vec<&str> = text.lines().collect();
    lines
        .windows(3)
        .filter_map(|w| {
            Some(ArtcraftPin {
                app: head.captures(w[0])?[1].to_owned(),
                version: version.captures(w[1])?[1].to_owned(),
                hash: hash.captures(w[2])?[1].to_owned(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn herdr_manifest_gives_version_and_checksum() {
        let sha = "a".repeat(64);
        let manifest =
            format!(r#"{{"version":"0.1.21","targets":{{"linux-x86_64":{{"sha256":"{sha}"}}}}}}"#);
        let got = herdr_latest(&manifest, "linux-x86_64").expect("valid manifest");
        assert_eq!(got, ("0.1.21".to_owned(), sha));
        assert!(herdr_latest(&manifest, "linux-riscv64").is_err());
    }

    #[test]
    fn herdr_manifest_rejects_a_version_that_could_escape_the_nix_string() {
        // The checksum is valid, so only the version can be the reason.
        let sha = "a".repeat(64);
        let manifest = format!(
            r#"{{"version":"1\"; x = \"","targets":{{"linux-x86_64":{{"sha256":"{sha}"}}}}}}"#
        );
        let err = herdr_latest(&manifest, "linux-x86_64").expect_err("unsafe version");
        assert!(err.to_string().contains("version"), "{err}");
    }

    #[test]
    fn version_keys_sort_numerically() {
        assert!(version_key("0.100") > version_key("0.99"));
        assert!(version_key("0.52.1.1") > version_key("0.52.1"));
        assert_eq!(version_key("123456789"), "123456789");
    }

    #[test]
    fn natural_order_reads_numbers() {
        let mut v = vec!["159.0.8154.7", "159.0.8154.10", "159.0.8154.2"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["159.0.8154.2", "159.0.8154.7", "159.0.8154.10"]);
        let mut w = vec!["1.2.3", "1.10.3", "1.2.10"];
        w.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(w, ["1.2.3", "1.2.10", "1.10.3"]);
    }

    #[test]
    fn apt_picks_the_newest_stanza_of_the_package() {
        let index = "Package: claude-desktop\nVersion: 1.9.0\nSHA256: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\nPackage: other\nVersion: 9.9.9\nSHA256: cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\n\nPackage: claude-desktop\nVersion: 1.10.0\nSHA256: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n";
        let (v, h) = apt_latest(index, "claude-desktop").unwrap();
        assert_eq!(v, "1.10.0");
        assert!(h.starts_with('b'));
        assert!(apt_latest(index, "missing").is_err());
    }

    #[test]
    fn github_tags_skip_drafts_prereleases_and_other_products() {
        let releases: Vec<Release> = serde_json::from_str(
            r#"[{"tag_name":"v2.0.0-rc1","prerelease":true},
                {"tag_name":"agent-server/v9","prerelease":false},
                {"tag_name":"v1.9.0","draft":true},
                {"tag_name":"v1.8.2"},
                {"tag_name":"v1.8.1"}]"#,
        )
        .unwrap();
        assert_eq!(newest_tag(&releases, "o/r", "^v[0-9]").unwrap(), "1.8.2");
        assert!(newest_tag(&releases, "o/r", "^zz").is_err());
    }

    #[test]
    fn rewrite_refuses_a_missing_pattern() {
        let text = "version = \"1\";\nhash = \"x\";\n";
        assert_eq!(
            apply(text, &[Swap::new("version = \"1\";", "version = \"2\";")]).unwrap(),
            "version = \"2\";\nhash = \"x\";\n"
        );
        assert!(apply(text, &[Swap::new("nope", "x")]).is_err());
        assert_eq!(extract(text, r#"version = "(?<x>[^"]+)""#).unwrap(), "1");
    }

    #[test]
    fn artcraft_pins_parse_and_render_back() {
        let text = "{\n  wordcraft = {\n    version = \"1.2.0\";\n    hash = \"sha256-A=\";\n  };\n  photocraft = {\n    version = \"0.3.1\";\n    hash = \"sha256-B=\";\n  };\n}\n";
        let pins = artcraft_pins(text);
        assert_eq!(pins.len(), 2);
        assert_eq!(pins[1].app, "photocraft");
        assert!(text.contains(&artcraft_entry("wordcraft", "1.2.0", "sha256-A=")));
    }
}
