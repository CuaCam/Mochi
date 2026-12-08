//! Skins: swappable visual styles. A skin carries a full [`Appearance`]; applying it
//! replaces the look while keeping character identity, personality and layer order.

use crate::color::Rgb;
use crate::model::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Skin {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    /// SPDX identifier for third-party skins; builtin skins are original work.
    #[serde(default)]
    pub license: String,
    pub appearance: Appearance,
}

impl Skin {
    /// Apply the skin to an appearance. The user's layer order is preserved.
    pub fn apply(&self, target: &mut Appearance) {
        let order = std::mem::take(&mut target.layer_order);
        *target = self.appearance.clone();
        target.layer_order = order;
    }

    pub fn from_json(s: &str) -> Result<Skin, serde_json::Error> {
        serde_json::from_str(s)
    }
}

fn pal(skin: u32, hair: u32, iris: u32, accent: u32, outfit: u32, o_acc: u32, shoes: u32, blush: u32, outline: u32) -> Palette {
    let c = |v: u32| Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    Palette {
        skin: c(skin),
        hair: c(hair),
        iris: c(iris),
        iris_accent: c(accent),
        outfit: c(outfit),
        outfit_accent: c(o_acc),
        shoes: c(shoes),
        blush: c(blush),
        outline: c(outline),
    }
}

fn base(palette: Palette, hair: HairStyle, eyes: EyeStyle, outfit: Outfit, acc: Vec<Accessory>) -> Appearance {
    Appearance {
        palette,
        hair_style: hair,
        eye_style: eyes,
        outfit,
        mouth_style: MouthStyle::Smile,
        shoe_style: ShoeStyle::Plain,
        accessories: acc,
        proportions: Proportions::default(),
        style: RenderStyle::default(),
        layer_order: default_layer_order(),
        sprite: None,
    }
}

fn acc(kind: AccessoryKind, attach: Attach, color: u32, offset: [f32; 2], scale: f32) -> Accessory {
    Accessory { kind, attach, color: Rgb((color >> 16) as u8, (color >> 8) as u8, color as u8), offset, scale }
}

fn mochi_vector() -> Appearance {
    let mut a = base(
        pal(0xffeee6, 0x3b2723, 0x3a2520, 0x8a5f50, 0xfaf4ee, 0x2a2024, 0xf6f3f0, 0xff9fae, 0x55372f),
        HairStyle::LongBlunt,
        EyeStyle::Doe,
        Outfit::OversizedHoodie,
        vec![
            acc(AccessoryKind::CatClip, Attach::HeadLeft, 0xffffff, [0.0, -0.05], 1.0),
            acc(AccessoryKind::NeckRibbon, Attach::Neck, 0x2a2024, [0.0, 0.0], 1.0),
            acc(AccessoryKind::SockBows, Attach::Legs, 0x2a2024, [0.0, 0.0], 1.0),
        ],
    );
    a.mouth_style = MouthStyle::Cat;
    a.shoe_style = ShoeStyle::Sneaker;
    a.style.outline_width = 0.7; a.proportions.head_scale = 0.75;
    a
}

pub fn builtin_skins() -> Vec<Skin> {
    let mk = |id: &str, name: &str, a: Appearance| Skin {
        id: id.into(),
        name: name.into(),
        author: "Mochi project".into(),
        license: "MIT".into(),
        appearance: a,
    };
    vec![
        mk("mochi", "Mochi (default)", mochi_vector()),
        mk("mochi-illustration", "Mochi (illustration, limited animation)", {
            let mut a = mochi_vector();
            a.sprite = Some("mochi".into());
            a
        }),
        mk(
            "sakura",
            "Sakura Twintails",
            base(
                pal(0xffe6d5, 0xf59ac0, 0x6f8cff, 0xb7f0ff, 0xfff4f8, 0xff7aa8, 0x8a5a7a, 0xff9fb0, 0x5a3350),
                HairStyle::Twintails,
                EyeStyle::Sparkle,
                Outfit::Sailor,
                vec![
                    acc(AccessoryKind::Ribbon, Attach::HeadLeft, 0xff5c8a, [0.0, 0.0], 1.0),
                    acc(AccessoryKind::Ribbon, Attach::HeadRight, 0xff5c8a, [0.0, 0.0], 1.0),
                    acc(AccessoryKind::Ahoge, Attach::HeadTop, 0xf59ac0, [0.0, 0.0], 1.0),
                ],
            ),
        ),
        mk(
            "midnight",
            "Midnight",
            base(
                pal(0xf7e1d3, 0x3a4a8c, 0xc86bff, 0xffe3ff, 0x2f3358, 0x8f9cff, 0x1d1f3a, 0xff9fb0, 0x1c1c3a),
                HairStyle::LongStraight,
                EyeStyle::Round,
                Outfit::Hoodie,
                vec![acc(AccessoryKind::CatEars, Attach::HeadTop, 0x3a4a8c, [0.0, 0.0], 1.0)],
            ),
        ),
        mk(
            "mint",
            "Mint Breeze",
            base(
                pal(0xffe9dc, 0x59c9a5, 0xff8f5a, 0xfff0c0, 0xe8fff6, 0x3fae8a, 0x5a8a7a, 0xffa8a0, 0x24574a),
                HairStyle::Ponytail,
                EyeStyle::Sparkle,
                Outfit::Dress,
                vec![
                    acc(AccessoryKind::Hairclip, Attach::HeadRight, 0xffd24a, [0.0, 0.0], 1.0),
                    acc(AccessoryKind::Scarf, Attach::Neck, 0xffd24a, [0.0, 0.0], 1.0),
                ],
            ),
        ),
        mk(
            "honey",
            "Honey Bob",
            base(
                pal(0xffe2cf, 0xf2b84b, 0x4fb3a0, 0xd6fff4, 0xfff0d0, 0xe07a3a, 0x7a4a2a, 0xff9a8a, 0x5a3a1a),
                HairStyle::Bob,
                EyeStyle::Sleepy,
                Outfit::Hoodie,
                vec![acc(AccessoryKind::Bow, Attach::HeadLeft, 0xe07a3a, [0.0, 0.0], 1.0)],
            ),
        ),
    ]
}

pub fn find_skin(id: &str) -> Option<Skin> {
    builtin_skins().into_iter().find(|s| s.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skins_have_unique_ids_and_full_layer_orders() {
        let skins = builtin_skins();
        let mut ids: Vec<_> = skins.iter().map(|s| s.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), skins.len());
        for s in &skins {
            assert_eq!(s.appearance.layer_order.len(), PartId::ALL.len());
        }
    }

    #[test]
    fn apply_keeps_custom_layer_order() {
        let mut a = find_skin("mochi").unwrap().appearance;
        a.move_layer(PartId::HairFront, 0);
        let custom = a.layer_order.clone();
        find_skin("midnight").unwrap().apply(&mut a);
        assert_eq!(a.layer_order, custom);
        assert_eq!(a.hair_style, HairStyle::LongStraight);
    }

    #[test]
    fn skin_json_roundtrip() {
        let s = find_skin("mint").unwrap();
        let json = serde_json::to_string_pretty(&s).unwrap();
        assert_eq!(Skin::from_json(&json).unwrap(), s);
    }
}
