//! Records what the user explicitly allowed. A grant is bound to the plugin id
//! *and* the hash of its manifest, so updating a plugin to ask for more
//! permissions requires fresh consent.

use crate::manifest::Permission;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grant {
    pub manifest_hash: String,
    pub permissions: BTreeSet<Permission>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct GrantStore {
    #[serde(default)]
    grants: BTreeMap<String, Grant>,
}

impl GrantStore {
    pub fn load(path: &Path) -> GrantStore {
        std::fs::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }

    /// Record consent. Only call this from an explicit user action in the UI/CLI.
    pub fn authorize(&mut self, id: &str, manifest_hash: &str, permissions: BTreeSet<Permission>) {
        self.grants.insert(id.to_string(), Grant { manifest_hash: manifest_hash.to_string(), permissions });
    }

    pub fn revoke(&mut self, id: &str) -> bool {
        self.grants.remove(id).is_some()
    }

    /// Permissions currently in force, or `None` if the plugin is not authorised for this exact manifest.
    pub fn effective(&self, id: &str, manifest_hash: &str) -> Option<&BTreeSet<Permission>> {
        self.grants.get(id).filter(|g| g.manifest_hash == manifest_hash).map(|g| &g.permissions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_are_bound_to_manifest_hash_and_persist() {
        let mut g = GrantStore::default();
        assert!(g.effective("p", "h1").is_none());
        g.authorize("p", "h1", [Permission::Interaction].into());
        assert!(g.effective("p", "h1").unwrap().contains(&Permission::Interaction));
        assert!(g.effective("p", "h2").is_none(), "changed manifest must lose its grant");

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("g.toml");
        g.save(&path).unwrap();
        let back = GrantStore::load(&path);
        assert!(back.effective("p", "h1").is_some());
        let mut back = back;
        assert!(back.revoke("p") && !back.revoke("p"));
        assert!(GrantStore::load(&dir.path().join("none.toml")).effective("p", "h1").is_none());
    }
}
