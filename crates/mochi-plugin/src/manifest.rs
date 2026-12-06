use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    /// Trigger actions such as walking or sitting.
    CharacterAction,
    /// Play gestures and set expressions.
    Animation,
    /// Register extra behaviour actions with the weighted selector.
    Behavior,
    /// Show speech bubbles.
    Interaction,
    /// Read geometry of other windows. Never grants titles or contents.
    WindowMetadata,
    /// Read/write a private data folder for the plugin.
    PluginStorage,
}

impl Permission {
    pub fn describe(self) -> &'static str {
        match self {
            Permission::CharacterAction => "Make the character perform actions",
            Permission::Animation => "Play animations and change expressions",
            Permission::Behavior => "Add new autonomous behaviours",
            Permission::Interaction => "Show speech bubbles",
            Permission::WindowMetadata => "See the position and size of other windows",
            Permission::PluginStorage => "Store its own data in a private folder",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Script,
    Native,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dependency {
    pub id: String,
    /// Minimum version, `major.minor.patch`.
    pub min_version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Plugin API this plugin targets, `major.minor`.
    pub api_version: String,
    pub kind: Kind,
    /// Script file (script plugins) or executable (native plugins), relative to the plugin folder.
    pub entry: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub permissions: BTreeSet<Permission>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ManifestError {
    #[error("manifest is not valid TOML/schema: {0}")]
    Parse(String),
    #[error("invalid plugin id {0:?}: use 3-48 chars of a-z, 0-9, '-', '_' or '.'")]
    BadId(String),
    #[error("invalid version {0:?}, expected major.minor.patch")]
    BadVersion(String),
    #[error("plugin targets API {plugin} but host provides {host}")]
    IncompatibleApi { plugin: String, host: String },
    #[error("entry path {0:?} must be a relative path inside the plugin folder")]
    BadEntry(String),
    #[error("name must be 1-60 characters")]
    BadName,
}

pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let mut it = s.split('.');
    let v = (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?);
    it.next().is_none().then_some(v)
}

fn parse_api(s: &str) -> Option<(u32, u32)> {
    let mut it = s.split('.');
    let v = (it.next()?.parse().ok()?, it.next()?.parse().ok()?);
    it.next().is_none().then_some(v)
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Manifest, ManifestError> {
        let m: Manifest = toml::from_str(text).map_err(|e| ManifestError::Parse(e.to_string()))?;
        m.validate()?;
        Ok(m)
    }

    pub fn validate(&self) -> Result<(), ManifestError> {
        let id_ok = (3..=48).contains(&self.id.len())
            && self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
            && !self.id.starts_with('.');
        if !id_ok {
            return Err(ManifestError::BadId(self.id.clone()));
        }
        if self.name.trim().is_empty() || self.name.chars().count() > 60 {
            return Err(ManifestError::BadName);
        }
        if parse_version(&self.version).is_none() {
            return Err(ManifestError::BadVersion(self.version.clone()));
        }
        for d in &self.dependencies {
            if parse_version(&d.min_version).is_none() {
                return Err(ManifestError::BadVersion(d.min_version.clone()));
            }
        }
        let host = format!("{}.{}", crate::HOST_API.0, crate::HOST_API.1);
        let (maj, min) = parse_api(&self.api_version).ok_or_else(|| ManifestError::IncompatibleApi { plugin: self.api_version.clone(), host: host.clone() })?;
        // Same major required; a plugin may not need a newer minor than the host has.
        if maj != crate::HOST_API.0 || min > crate::HOST_API.1 {
            return Err(ManifestError::IncompatibleApi { plugin: self.api_version.clone(), host });
        }
        let e = std::path::Path::new(&self.entry);
        let escapes = e.is_absolute()
            || self.entry.is_empty()
            || e.components().any(|c| !matches!(c, std::path::Component::Normal(_)))
            || self.entry.contains('\\');
        if escapes {
            return Err(ManifestError::BadEntry(self.entry.clone()));
        }
        Ok(())
    }
}

/// FNV-1a over the raw manifest text: any edit invalidates earlier grants.
pub fn manifest_hash(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(id: &str, api: &str, entry: &str) -> String {
        format!("id = \"{id}\"\nname = \"Demo\"\nversion = \"1.2.3\"\napi_version = \"{api}\"\nkind = \"script\"\nentry = \"{entry}\"\npermissions = [\"interaction\"]\n")
    }

    #[test]
    fn valid_manifest_parses() {
        let m = Manifest::parse(&text("demo.plugin", "1.0", "main.rhai")).unwrap();
        assert!(m.permissions.contains(&Permission::Interaction));
    }

    #[test]
    fn rejects_bad_ids_versions_and_apis() {
        assert!(matches!(Manifest::parse(&text("A", "1.0", "m.rhai")), Err(ManifestError::BadId(_))));
        assert!(matches!(Manifest::parse(&text("../x", "1.0", "m.rhai")), Err(ManifestError::BadId(_))));
        assert!(matches!(Manifest::parse(&text("demo", "2.0", "m.rhai")), Err(ManifestError::IncompatibleApi { .. })));
        assert!(matches!(Manifest::parse(&text("demo", "1.9", "m.rhai")), Err(ManifestError::IncompatibleApi { .. })));
        assert!(matches!(Manifest::parse(&text("demo", "x", "m.rhai")), Err(ManifestError::IncompatibleApi { .. })));
        assert!(Manifest::parse(&text("demo", "1.0", "m.rhai").replace("1.2.3", "1.2")).is_err());
    }

    #[test]
    fn rejects_entries_that_escape_the_folder() {
        for e in ["../evil", "/etc/passwd", "a/../../b", "", "C:\\\\x", "a\\\\b"] {
            assert!(matches!(Manifest::parse(&text("demo", "1.0", e)), Err(ManifestError::BadEntry(_))), "{e}");
        }
        assert!(Manifest::parse(&text("demo", "1.0", "sub/main.rhai")).is_ok());
    }

    #[test]
    fn unknown_permission_is_a_parse_error() {
        let t = text("demo", "1.0", "m.rhai").replace("interaction", "root_access");
        assert!(matches!(Manifest::parse(&t), Err(ManifestError::Parse(_))));
    }

    #[test]
    fn hash_changes_with_any_edit() {
        assert_ne!(manifest_hash("a"), manifest_hash("a "));
    }
}
