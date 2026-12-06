//! Ready-made characters built on the builtin skins.

use crate::model::*;
use crate::skin::{builtin_skins, find_skin};

pub fn default_character() -> CharacterDef {
    from_skin("mochi-default", "Mochi", "mochi", PersonalityDef::default())
}

pub fn from_skin(id: &str, name: &str, skin_id: &str, personality: PersonalityDef) -> CharacterDef {
    let skin = find_skin(skin_id).unwrap_or_else(|| builtin_skins().remove(0));
    CharacterDef {
        format_version: CHARACTER_FORMAT_VERSION,
        id: id.into(),
        name: name.into(),
        skin: skin.id.clone(),
        appearance: skin.appearance,
        personality,
    }
}

pub fn presets() -> Vec<CharacterDef> {
    vec![
        default_character(),
        from_skin(
            "yoru",
            "Yoru",
            "midnight",
            PersonalityDef { energetic: 0.3, playful: 0.4, calm: 0.9, gentle: 0.6, curious: 0.8, adaptive: 0.6 },
        ),
        from_skin(
            "mint",
            "Mint",
            "mint",
            PersonalityDef { energetic: 0.9, playful: 0.9, calm: 0.3, gentle: 0.6, curious: 0.7, adaptive: 0.5 },
        ),
        from_skin(
            "hachi",
            "Hachi",
            "honey",
            PersonalityDef { energetic: 0.5, playful: 0.6, calm: 0.6, gentle: 0.9, curious: 0.5, adaptive: 0.8 },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_unique_ids() {
        let p = presets();
        let mut ids: Vec<_> = p.iter().map(|c| c.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), p.len());
    }
}
