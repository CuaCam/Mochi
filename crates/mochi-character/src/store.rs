//! Saving, loading, duplicating and listing characters in a directory of JSON files.

use crate::model::*;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid character file {path}: {source}")]
    Parse { path: PathBuf, source: serde_json::Error },
    #[error("unsupported character format version {0}")]
    UnsupportedVersion(u32),
    #[error("invalid character id {0:?}")]
    InvalidId(String),
    #[error("character {0:?} not found")]
    NotFound(String),
}

pub struct CharacterStore {
    dir: PathBuf,
}

/// Ids become file names, so they are restricted to a safe alphabet.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl CharacterStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self, id: &str) -> Result<PathBuf, StoreError> {
        if valid_id(id) {
            Ok(self.dir.join(format!("{id}.json")))
        } else {
            Err(StoreError::InvalidId(id.to_string()))
        }
    }

    pub fn save(&self, c: &CharacterDef) -> Result<(), StoreError> {
        let path = self.path(&c.id)?;
        std::fs::create_dir_all(&self.dir)?;
        let json = serde_json::to_string_pretty(c).map_err(|e| StoreError::Parse { path: path.clone(), source: e })?;
        // Write then rename so a crash never leaves a half-written character.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn load(&self, id: &str) -> Result<CharacterDef, StoreError> {
        let path = self.path(id)?;
        let text = std::fs::read_to_string(&path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                StoreError::NotFound(id.to_string())
            } else {
                e.into()
            }
        })?;
        load_from_str(&text, &path)
    }

    pub fn list(&self) -> Result<Vec<CharacterDef>, StoreError> {
        let mut out = Vec::new();
        let rd = match std::fs::read_dir(&self.dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(e) => return Err(e.into()),
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            match std::fs::read_to_string(&p).map_err(StoreError::from).and_then(|t| load_from_str(&t, &p)) {
                Ok(c) => out.push(c),
                // One corrupt file must not hide the rest of the user's characters.
                Err(e) => eprintln!("mochi: skipping character file {}: {e}", p.display()),
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        Ok(out)
    }

    pub fn delete(&self, id: &str) -> Result<(), StoreError> {
        let path = self.path(id)?;
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(StoreError::NotFound(id.into())),
            Err(e) => Err(e.into()),
        }
    }

    /// Copy a character under a fresh id and a "(copy)" name, and save it.
    pub fn duplicate(&self, id: &str) -> Result<CharacterDef, StoreError> {
        let mut c = self.load(id)?;
        let mut n = 2;
        let base = c.id.clone();
        let new_id = loop {
            let candidate = format!("{base}-copy{}", if n == 2 { String::new() } else { n.to_string() });
            if !self.path(&candidate)?.exists() {
                break candidate;
            }
            n += 1;
        };
        c.id = new_id;
        c.name = format!("{} (copy)", c.name);
        self.save(&c)?;
        Ok(c)
    }

    /// Ensure at least the default character exists; returns the character list.
    pub fn ensure_default(&self) -> Result<Vec<CharacterDef>, StoreError> {
        let list = self.list()?;
        if !list.is_empty() {
            return Ok(list);
        }
        let def = crate::presets::default_character();
        self.save(&def)?;
        Ok(vec![def])
    }
}

fn load_from_str(text: &str, path: &Path) -> Result<CharacterDef, StoreError> {
    let mut c: CharacterDef =
        serde_json::from_str(text).map_err(|e| StoreError::Parse { path: path.to_path_buf(), source: e })?;
    if c.format_version > CHARACTER_FORMAT_VERSION {
        return Err(StoreError::UnsupportedVersion(c.format_version));
    }
    c.format_version = CHARACTER_FORMAT_VERSION;
    sanitize(&mut c);
    Ok(c)
}

/// Clamp user-editable numbers into ranges the renderer is designed for, and make
/// sure the layer order has no duplicates.
pub fn sanitize(c: &mut CharacterDef) {
    let p = &mut c.appearance.proportions;
    p.head_scale = p.head_scale.clamp(0.7, 1.4);
    p.body_scale = p.body_scale.clamp(0.7, 1.4);
    p.eye_scale = p.eye_scale.clamp(0.6, 1.5);
    p.hair_volume = p.hair_volume.clamp(0.6, 1.5);
    let s = &mut c.appearance.style;
    s.outline_width = s.outline_width.clamp(0.0, 4.0);
    s.shading = s.shading.clamp(0.0, 0.6);
    s.highlight = s.highlight.clamp(0.0, 1.0);
    s.secondary_motion = s.secondary_motion.clamp(0.0, 2.0);
    for acc in &mut c.appearance.accessories {
        acc.scale = acc.scale.clamp(0.3, 2.5);
        acc.offset[0] = acc.offset[0].clamp(-2.0, 2.0);
        acc.offset[1] = acc.offset[1].clamp(-2.0, 2.0);
    }
    let mut seen = Vec::new();
    c.appearance.layer_order.retain(|p| {
        if seen.contains(p) {
            false
        } else {
            seen.push(*p);
            true
        }
    });
    let pers = &mut c.personality;
    for v in [&mut pers.energetic, &mut pers.playful, &mut pers.calm, &mut pers.gentle, &mut pers.curious, &mut pers.adaptive] {
        *v = v.clamp(0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::default_character;

    #[test]
    fn save_load_roundtrip_duplicate_delete() {
        let dir = tempfile::tempdir().unwrap();
        let store = CharacterStore::new(dir.path());
        let c = default_character();
        store.save(&c).unwrap();
        assert_eq!(store.load(&c.id).unwrap(), c);
        let d = store.duplicate(&c.id).unwrap();
        let d2 = store.duplicate(&c.id).unwrap();
        assert_ne!(d.id, c.id);
        assert_ne!(d.id, d2.id);
        assert_eq!(store.list().unwrap().len(), 3);
        store.delete(&d.id).unwrap();
        assert!(matches!(store.load(&d.id), Err(StoreError::NotFound(_))));
    }

    #[test]
    fn rejects_path_traversal_ids() {
        let dir = tempfile::tempdir().unwrap();
        let store = CharacterStore::new(dir.path());
        let mut c = default_character();
        c.id = "../evil".into();
        assert!(matches!(store.save(&c), Err(StoreError::InvalidId(_))));
        assert!(matches!(store.load("a/b"), Err(StoreError::InvalidId(_))));
    }

    #[test]
    fn corrupt_file_does_not_hide_others() {
        let dir = tempfile::tempdir().unwrap();
        let store = CharacterStore::new(dir.path());
        store.save(&default_character()).unwrap();
        std::fs::write(dir.path().join("broken.json"), "{ nope").unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
    }

    #[test]
    fn future_versions_rejected_and_values_clamped() {
        let dir = tempfile::tempdir().unwrap();
        let store = CharacterStore::new(dir.path());
        let mut c = default_character();
        c.appearance.proportions.head_scale = 99.0;
        store.save(&c).unwrap();
        assert_eq!(store.load(&c.id).unwrap().appearance.proportions.head_scale, 1.4);

        let mut v = serde_json::to_value(&c).unwrap();
        v["format_version"] = 99.into();
        std::fs::write(dir.path().join("mochi-default.json"), v.to_string()).unwrap();
        assert!(matches!(store.load(&c.id), Err(StoreError::UnsupportedVersion(99))));
    }

    #[test]
    fn ensure_default_creates_character_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = CharacterStore::new(dir.path().join("nested"));
        assert_eq!(store.ensure_default().unwrap().len(), 1);
        assert_eq!(store.ensure_default().unwrap().len(), 1);
    }
}
