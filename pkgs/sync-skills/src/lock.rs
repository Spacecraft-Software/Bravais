// SPDX-License-Identifier: GPL-3.0-or-later
//
// The `construct` input as flake.lock pins it — the single source of truth
// for `.github/skills/` — and the store path of exactly that source.

use std::process::{Command, Stdio};

use serde_json::Value;

/// The flake input whose skills are vendored.
const INPUT: &str = "construct";

/// The locked `construct` source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub owner: String,
    pub repo: String,
    pub rev: String,
    /// The lock's NAR hash, passed to `nix flake prefetch` so a source that
    /// does not match the lock is refused rather than vendored.
    pub nar_hash: Option<String>,
}

impl Pin {
    /// Read the pin out of the text of a flake.lock.
    ///
    /// The node is found through `nodes.root.inputs.construct` rather than
    /// assumed to be called `construct`: a lock names a node `construct_2`
    /// when two inputs of that name meet.
    pub fn from_lock(text: &str) -> Result<Self, String> {
        let lock: Value =
            serde_json::from_str(text).map_err(|e| format!("flake.lock is not JSON: {e}"))?;
        let node = match &lock["nodes"]["root"]["inputs"][INPUT] {
            Value::String(name) => name.as_str(),
            _ => return Err(format!("flake.lock has no `{INPUT}` input")),
        };
        let locked = &lock["nodes"][node]["locked"];
        let field = |k: &str| locked[k].as_str().map(str::to_owned);
        match field("type").as_deref() {
            Some("github") => {}
            other => {
                return Err(format!(
                    "`{INPUT}` is locked as type {}, not github",
                    other.unwrap_or("(none)")
                ));
            }
        }
        let need = |k: &str| field(k).ok_or_else(|| format!("`{INPUT}` lock has no `{k}`"));
        Ok(Self {
            owner: need("owner")?,
            repo: need("repo")?,
            rev: need("rev")?,
            nar_hash: field("narHash"),
        })
    }

    /// The flake reference of exactly this revision.
    pub fn flake_ref(&self) -> String {
        let base = format!("github:{}/{}/{}", self.owner, self.repo, self.rev);
        match &self.nar_hash {
            Some(h) => format!("{base}?narHash={h}"),
            None => base,
        }
    }

    /// The first eight characters of the revision, for messages.
    pub fn short(&self) -> &str {
        self.rev.get(..8).unwrap_or(&self.rev)
    }

    /// Fetch this revision into the store and return its path. One
    /// repository only — not `nix flake archive`, which would also fetch
    /// nixpkgs for nothing. Cached by Nix after the first run.
    pub fn fetch(&self) -> Result<String, String> {
        let out = Command::new("nix")
            .args([
                "--extra-experimental-features",
                "nix-command flakes",
                "flake",
                "prefetch",
                "--json",
            ])
            .arg(self.flake_ref())
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()
            .map_err(|e| format!("nix could not run: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "nix flake prefetch {} failed ({})",
                self.flake_ref(),
                out.status
            ));
        }
        let v: Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("nix flake prefetch printed no JSON: {e}"))?;
        v["storePath"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "nix flake prefetch printed no storePath".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = r#"{
      "nodes": {
        "construct_2": { "locked": {
          "type": "github", "owner": "Spacecraft-Software", "repo": "Construct",
          "rev": "06b9fcde767a4a88db2584b2bf8b75603a1e5bf3",
          "narHash": "sha256-7THHS3IpvCEeu6cZb8myJaBLTkHeMggoIyMkZ8dVCtE="
        } },
        "root": { "inputs": { "construct": "construct_2" } }
      },
      "root": "root", "version": 7
    }"#;

    #[test]
    fn the_pin_follows_the_root_input_to_its_node() {
        let p = Pin::from_lock(LOCK).unwrap();
        assert_eq!(p.short(), "06b9fcde");
        assert_eq!(
            p.flake_ref(),
            "github:Spacecraft-Software/Construct/06b9fcde767a4a88db2584b2bf8b75603a1e5bf3\
             ?narHash=sha256-7THHS3IpvCEeu6cZb8myJaBLTkHeMggoIyMkZ8dVCtE="
        );
    }

    #[test]
    fn a_lock_without_the_input_or_of_another_type_is_refused() {
        assert!(Pin::from_lock(r#"{"nodes":{"root":{"inputs":{}}}}"#).is_err());
        let path = LOCK.replace(r#""type": "github""#, r#""type": "path""#);
        assert!(Pin::from_lock(&path).unwrap_err().contains("type path"));
        assert!(Pin::from_lock("not json").is_err());
    }
}
