// SPDX-License-Identifier: GPL-3.0-or-later
//
// The system build's downloads: telling a failed download from a broken
// build, and keeping what was downloaded.
//
// On 2026-12-11 a two-hour run failed because one crate in a cargo vendor
// bundle stalled for ten seconds (nixpkgs' fetcher gives up on the whole
// bundle after that), and the bundle had to be fetched at all only because
// the garbage collection before the build had deleted the copy a test build
// fetched that morning. This module serves both fixes:
//
// - `classify` looks at what a failed `nix build --keep-going` left unbuilt
//   and decides whether every derivation that actually failed is a download
//   (a fixed-output derivation). Only then is a retry worth anything.
// - `keep` registers the fixed-output inputs of the system just switched to
//   as GC roots, so the next build never downloads an unchanged one again.
//
// Both read `.drv` files directly (ATerm) rather than `nix derivation show`,
// whose JSON shape has changed between Nix releases.

#![expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "Nix store derivations always end in exactly `.drv`"
)]

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The `Derive([("out","<path>","<algo>","<hash>")` head of a `.drv` file:
/// the output path when the derivation is fixed-output (its algorithm field
/// is non-empty), `None` for an ordinary derivation or anything unparsable.
pub fn fixed_output_path(drv_text: &str) -> Option<String> {
    let rest = drv_text.strip_prefix("Derive([(")?;
    let tuple = &rest[..rest.find(')')?];
    let fields: Vec<&str> = tuple.split(',').map(|f| f.trim_matches('"')).collect();
    match fields.as_slice() {
        [_, path, algo, _] if !algo.is_empty() && path.starts_with("/nix/store/") => {
            Some((*path).to_owned())
        }
        _ => None,
    }
}

/// The input derivations a `.drv` file names: every `("/nix/store/….drv",[`
/// entry. Environment values are `("name","value")` pairs, never followed by
/// `",[`, so they cannot be mistaken for one.
pub fn input_drvs(drv_text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = drv_text;
    while let Some(start) = rest.find("(\"/nix/store/") {
        let after = &rest[start + 2..];
        let Some(end) = after.find('"') else { break };
        let candidate = &after[..end];
        if candidate.ends_with(".drv") && after[end..].starts_with("\",[") {
            found.push(candidate.to_owned());
        }
        rest = &after[end..];
    }
    found
}

/// The derivations `nix build --dry-run` says it would still build: the
/// indented store paths under the "will be built" heading (singular or
/// plural), not those under "will be fetched".
pub fn parse_dry_run(text: &str) -> Vec<String> {
    let mut drvs = Vec::new();
    let mut in_built = false;
    for line in text.lines() {
        if !line.starts_with(char::is_whitespace) {
            in_built = line.contains("will be built");
            continue;
        }
        let path = line.trim();
        if in_built && path.starts_with("/nix/store/") && path.ends_with(".drv") {
            drvs.push(path.to_owned());
        }
    }
    drvs
}

/// The derivations that actually failed: those still missing whose own
/// inputs are all present. A missing derivation with a missing input is only
/// waiting on it.
pub fn frontier(missing: &[(String, Vec<String>)]) -> Vec<String> {
    let set: HashSet<&str> = missing.iter().map(|(d, _)| d.as_str()).collect();
    missing
        .iter()
        .filter(|(_, inputs)| !inputs.iter().any(|i| set.contains(i.as_str())))
        .map(|(d, _)| d.clone())
        .collect()
}

/// A derivation's name without its store directory, hash or `.drv`
/// (`steelbore-cosmic-banner-0.1.0-vendor-staging`), for messages.
pub fn short_name(drv: &str) -> String {
    let base = drv.rsplit('/').next().unwrap_or(drv);
    let base = base.strip_suffix(".drv").unwrap_or(base);
    base.split_once('-')
        .map_or(base, |(_, name)| name)
        .to_owned()
}

/// What a failed system build left behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Every derivation that failed is a download: these `.drv` paths.
    Downloads(Vec<String>),
    /// Something else failed (or nothing could be told), so a retry would
    /// fail the same way.
    Other,
}

/// Ask Nix what the system build would still build, and decide whether
/// what failed was only downloads.
pub fn classify(flake_dir: &str, attr: &str) -> Failure {
    let Ok(out) = Command::new("nix")
        .args([
            "build",
            "--dry-run",
            "--option",
            "warn-dirty",
            "false",
            attr,
        ])
        .current_dir(flake_dir)
        .stdin(Stdio::null())
        .output()
    else {
        return Failure::Other;
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let mut missing = Vec::new();
    let mut fixed = HashSet::new();
    for drv in parse_dry_run(&text) {
        let Ok(body) = std::fs::read_to_string(&drv) else {
            return Failure::Other;
        };
        if fixed_output_path(&body).is_some() {
            fixed.insert(drv.clone());
        }
        missing.push((drv, input_drvs(&body)));
    }
    let failed = frontier(&missing);
    if !failed.is_empty() && failed.iter().all(|d| fixed.contains(d)) {
        Failure::Downloads(failed)
    } else {
        Failure::Other
    }
}

/// Fetch one failed download again on its own, its output captured (never
/// shown in the UI). `Err` carries a hash mismatch: the pinned hash is wrong,
/// which no retry fixes. `Ok(false)` is another failure, a network one as far
/// as can be told.
pub fn refetch(drv: &str, max_silent_time: &str) -> Result<bool, String> {
    let out = Command::new("nix")
        .args([
            "build",
            "--no-link",
            "--option",
            "max-silent-time",
            max_silent_time,
        ])
        .arg(format!("{drv}^*"))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(true);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    if err.contains("hash mismatch") {
        return Err(format!("{}: hash mismatch", short_name(drv)));
    }
    Ok(false)
}

/// The fixed-output inputs of `system` that are on disk: the outputs of
/// every fixed-output derivation in its build closure.
pub fn downloads_of(system: &str) -> Result<Vec<String>, String> {
    let deriver = query(&["--query", "--deriver", system])?;
    let deriver = deriver.trim();
    if !deriver.ends_with(".drv") {
        return Err(format!("no deriver for {system}"));
    }
    let closure = query(&["--query", "--requisites", deriver])?;
    let mut kept = Vec::new();
    for drv in closure.lines().filter(|l| l.ends_with(".drv")) {
        let Ok(body) = std::fs::read_to_string(drv) else {
            continue;
        };
        if let Some(out) = fixed_output_path(&body) {
            if Path::new(&out).exists() {
                kept.push(out);
            }
        }
    }
    kept.sort();
    kept.dedup();
    Ok(kept)
}

/// Make `paths` the set of GC roots under `dir`, replacing the previous set:
/// the new set is built beside it and moved into place, so a failure part-way
/// leaves the old roots standing. Returns the number of paths kept.
pub fn keep(dir: &Path, paths: &[String]) -> Result<usize, String> {
    let fresh: PathBuf = dir.with_extension("new");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
    for (k, chunk) in paths.chunks(200).enumerate() {
        let status = Command::new("nix-store")
            .arg("--add-root")
            .arg(fresh.join(format!("c{k}")))
            .arg("--realise")
            .args(chunk)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("nix-store --add-root failed ({status})"));
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    std::fs::rename(&fresh, dir).map_err(|e| e.to_string())?;
    Ok(paths.len())
}

/// The total NAR size of `paths`, in bytes (`nix path-info --size`).
pub fn size_of(paths: &[String]) -> u64 {
    let mut total = 0;
    for chunk in paths.chunks(200) {
        let Ok(out) = Command::new("nix")
            .args(["path-info", "--size"])
            .args(chunk)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            continue;
        };
        total += String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.split_whitespace().last()?.parse::<u64>().ok())
            .sum::<u64>();
    }
    total
}

fn query(args: &[&str]) -> Result<String, String> {
    let out = Command::new("nix-store")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "nix-store {} failed ({})",
            args.join(" "),
            out.status
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOD: &str = r#"Derive([("out","/nix/store/q9q-patch-2.5.9.tar.gz","sha256","ecb5")],[],[],"builtin","builtin:fetchurl",[],[("builder","builtin:fetchurl")])"#;
    const PLAIN: &str = r#"Derive([("out","/nix/store/abc-hello","","")],[("/nix/store/111-src.tar.gz.drv",["out"]),("/nix/store/222-bash.drv",["out"])],["/nix/store/s-builder.sh"],"x86_64-linux","/bin/sh",[],[("note","/nix/store/333-decoy.drv"),("out","/nix/store/abc-hello")])"#;

    #[test]
    fn a_fixed_output_derivation_names_its_output() {
        assert_eq!(
            fixed_output_path(FOD).as_deref(),
            Some("/nix/store/q9q-patch-2.5.9.tar.gz")
        );
        assert_eq!(fixed_output_path(PLAIN), None);
        assert_eq!(fixed_output_path("not a derivation"), None);
    }

    #[test]
    fn inputs_are_read_from_the_input_list_only() {
        assert_eq!(
            input_drvs(PLAIN),
            ["/nix/store/111-src.tar.gz.drv", "/nix/store/222-bash.drv"]
        );
        assert_eq!(input_drvs(FOD), Vec::<String>::new());
    }

    #[test]
    fn dry_run_lists_only_what_will_be_built() {
        let text = "these 2 derivations will be built:\n  /nix/store/a-x.drv\n  /nix/store/b-y.drv\nthese 3 paths will be fetched (1 MiB download):\n  /nix/store/c-z\n  /nix/store/d-w.drv\n";
        assert_eq!(
            parse_dry_run(text),
            ["/nix/store/a-x.drv", "/nix/store/b-y.drv"]
        );
        let single = "this derivation will be built:\n  /nix/store/p-probe.drv\n";
        assert_eq!(parse_dry_run(single), ["/nix/store/p-probe.drv"]);
        assert_eq!(parse_dry_run(""), Vec::<String>::new());
    }

    #[test]
    fn the_frontier_is_what_failed_not_what_waited() {
        let missing = vec![
            (
                "/nix/store/s-system.drv".to_owned(),
                vec!["/nix/store/p-pkg.drv".to_owned()],
            ),
            (
                "/nix/store/p-pkg.drv".to_owned(),
                vec!["/nix/store/v-vendor.drv".to_owned()],
            ),
            (
                "/nix/store/v-vendor.drv".to_owned(),
                vec!["/nix/store/present.drv".to_owned()],
            ),
        ];
        assert_eq!(frontier(&missing), ["/nix/store/v-vendor.drv"]);
    }

    #[test]
    fn short_names_drop_the_hash() {
        assert_eq!(
            short_name("/nix/store/gdirq-steelbore-cosmic-banner-0.1.0-vendor-staging.drv"),
            "steelbore-cosmic-banner-0.1.0-vendor-staging"
        );
    }
}
