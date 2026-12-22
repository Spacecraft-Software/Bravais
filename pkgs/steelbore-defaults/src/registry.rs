// SPDX-License-Identifier: GPL-3.0-or-later
//
// The declared side: lib/default-apps.nix as JSON, which Home Manager links to
// `$XDG_CONFIG_HOME/steelbore/default-apps.json`. A role owns a list of types
// and names the application that opens them.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub desktop_id: String,
    pub mime_types: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub role: String,
    pub desktop_id: String,
    /// The role's types, less those the application cannot open.
    pub mime_types: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Registry {
    pub roles: BTreeMap<String, Role>,
    pub catalog: BTreeMap<String, Candidate>,
}

/// `pdf-viewer`, `pdfViewer` and `PDFviewer` are one role.
fn key(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '-' | '_' | ' '))
        .flat_map(char::to_lowercase)
        .collect()
}

impl Registry {
    /// A missing file is an empty registry: types can still be listed and set
    /// one by one.
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn role(&self, name: &str) -> Option<(&str, &Role)> {
        let wanted = key(name);
        self.roles
            .iter()
            .find(|(n, _)| key(n) == wanted)
            .map(|(n, r)| (n.as_str(), r))
    }

    /// The role that owns a type, and the application declared for it.
    pub fn owner(&self, kind: &str) -> Option<(&str, &str)> {
        self.roles
            .iter()
            .find(|(_, r)| r.mime_types.iter().any(|t| t == kind))
            .map(|(n, r)| (n.as_str(), r.desktop_id.as_str()))
    }

    /// The types `app` takes over with a role: its own narrower list when the
    /// catalog has one, else all of the role's.
    pub fn types_for<'a>(&'a self, name: &str, role: &'a Role, app: &str) -> &'a [String] {
        self.catalog
            .values()
            .find(|c| c.role == name && c.desktop_id == app)
            .map_or(&role.mime_types, |c| &c.mime_types)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrower_application_keeps_its_own_list() {
        let r: Registry = serde_json::from_str(
            r#"{"roles":{"imageViewer":{"desktopId":"a.desktop","mimeTypes":["i/a","i/b"],"slug":"a"}},
                "catalog":{"b":{"role":"imageViewer","desktopId":"b.desktop","mimeTypes":["i/a"]}}}"#,
        )
        .unwrap();
        let (name, role) = r.role("image-viewer").unwrap();
        assert_eq!(r.types_for(name, role, "b.desktop"), ["i/a"]);
        assert_eq!(r.types_for(name, role, "z.desktop").len(), 2);
        assert_eq!(r.owner("i/b"), Some(("imageViewer", "a.desktop")));
        assert!(r.role("nope").is_none());
    }
}
