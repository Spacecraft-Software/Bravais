// SPDX-License-Identifier: GPL-3.0-or-later
//
// Settings: the system file NixOS writes (`steelbore.menu.*`) and the user's
// own. Both are JSON and optional:
//
//   {
//     "allow": ["VSCodium"],
//     "accessibility": { "enabled": false },
//     "keys": { "down": ["down", "j"], "quit": ["q"] }
//   }
//
// Allowed names add up; for the rest the user's file wins.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{json, Value};

/// Written by modules/desktops/menu.nix.
pub const SYSTEM_FILE: &str = "/etc/steelbore/menu.json";
/// Read instead of [`SYSTEM_FILE`]; the tests use it.
pub const SYSTEM_ENV: &str = "STEELBORE_MENU_CONFIG";

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default)]
pub struct Accessibility {
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Names whose duplicates are left alone.
    pub allow: Vec<String>,
    pub accessibility: Accessibility,
    /// Keys of the interactive view, by action (explore.rs).
    pub keys: BTreeMap<String, Vec<String>>,
}

pub fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// `$XDG_CONFIG_HOME`, or `~/.config`.
pub fn home() -> Option<PathBuf> {
    env_path("XDG_CONFIG_HOME").or_else(|| env_path("HOME").map(|h| h.join(".config")))
}

/// Both files, merged. The error names the file that is wrong.
pub fn load() -> Result<Config, (PathBuf, String)> {
    let system = env_path(SYSTEM_ENV).unwrap_or_else(|| PathBuf::from(SYSTEM_FILE));
    let mut out = read(&system)?;
    if let Some(user) = home().map(|d| d.join("steelbore/menu.json")) {
        let user = read(&user)?;
        out.allow.extend(user.allow);
        out.accessibility.enabled = user.accessibility.enabled.or(out.accessibility.enabled);
        out.keys.extend(user.keys);
    }
    Ok(out)
}

fn read(path: &Path) -> Result<Config, (PathBuf, String)> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| (path.to_path_buf(), e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err((path.to_path_buf(), e.to_string())),
    }
}

/// The variables this tool reads, for `schema`.
pub fn environment() -> Value {
    let system = format!("system settings file, read instead of {SYSTEM_FILE}");
    json!({
        SYSTEM_ENV: system,
        "SPACECRAFT_THEME": "theme slug; --theme and the user's theme.toml beat it",
        "SPACECRAFT_A11Y": "1 or 0: accessible mode",
        "AI_AGENT, AGENT, CI": "JSON output, no colour, no questions",
        "NO_COLOR, FORCE_COLOR, CLICOLOR": "colour; FORCE_COLOR beats NO_COLOR"
    })
}
