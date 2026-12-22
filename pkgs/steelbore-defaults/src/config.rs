// SPDX-License-Identifier: GPL-3.0-or-later
//
// Settings of the person, not the choices themselves (store.rs). Optional,
// `$XDG_CONFIG_HOME/steelbore/defaults.json`:
//
//   {
//     "accessibility": { "enabled": false },
//     "keys": { "down": ["down", "j"], "quit": ["q"] }
//   }

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{json, Value};

/// The registry file, read instead of the one Home Manager links; the tests
/// use it.
pub const REGISTRY_ENV: &str = "STEELBORE_DEFAULTS_REGISTRY";

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default)]
pub struct Accessibility {
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub accessibility: Accessibility,
    /// Keys of the interactive view, by action (explore.rs).
    pub keys: BTreeMap<String, Vec<String>>,
}

pub fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// The absolute directories of a `PATH`-like variable.
pub fn env_list(name: &str) -> Vec<PathBuf> {
    std::env::var_os(name).map_or_else(Vec::new, |v| {
        std::env::split_paths(&v)
            .filter(|p| p.is_absolute())
            .collect()
    })
}

/// `$XDG_CONFIG_HOME`, or `~/.config`.
pub fn home() -> Option<PathBuf> {
    env_path("XDG_CONFIG_HOME").or_else(|| env_path("HOME").map(|h| h.join(".config")))
}

/// The error names the file that is wrong.
pub fn load() -> Result<Config, (PathBuf, String)> {
    let Some(path) = home().map(|d| d.join("steelbore/defaults.json")) else {
        return Ok(Config::default());
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| (path, e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err((path, e.to_string())),
    }
}

/// The variables this tool reads, for `schema`.
pub fn environment() -> Value {
    json!({
        REGISTRY_ENV: "role registry, read instead of $XDG_CONFIG_HOME/steelbore/default-apps.json",
        "XDG_CURRENT_DESKTOP": "whose defaults `type list` and `type get` report",
        "SPACECRAFT_THEME": "theme slug; --theme and the user's theme.toml beat it",
        "SPACECRAFT_A11Y": "1 or 0: accessible mode",
        "AI_AGENT, AGENT, CI": "JSON output, no colour, no questions",
        "NO_COLOR, FORCE_COLOR, CLICOLOR": "colour; FORCE_COLOR beats NO_COLOR"
    })
}
