//! Serializable character description. Nothing in here knows how to draw;
//! the renderer interprets this data.

use crate::color::Rgb;
use serde::{Deserialize, Serialize};

/// Independently editable drawable parts. The render order is data
/// ([`Appearance::layer_order`]), not code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartId {
    HairBack,
    Legs,
    Feet,
    Torso,
    /// Outfit plus neck/waist accessories (scarf, belt bow).
    Clothing,
    Arms,
    Head,
    Face,
    Eyes,
    Eyebrows,
    Mouth,
    HairFront,
    /// Head-attached accessories (ribbons, ears, clips, ahoge).
    Accessories,
    /// Drawn last so hands can overlap the face (yawning, shy).
    Hands,
}

impl PartId {
    pub const ALL: [PartId; 14] = [
        PartId::HairBack,
        PartId::Legs,
        PartId::Feet,
        PartId::Torso,
        PartId::Clothing,
        PartId::Arms,
        PartId::Head,
        PartId::Face,
        PartId::Eyes,
        PartId::Eyebrows,
        PartId::Mouth,
        PartId::HairFront,
        PartId::Accessories,
        PartId::Hands,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HairStyle {
    Twintails,
    Bob,
    Ponytail,
    LongStraight,
    /// Very long hair with a blunt fringe and long side locks in front of the shoulders.
    LongBlunt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EyeStyle {
    Round,
    Sparkle,
    Sleepy,
    /// Large soft dark eyes with a filled iris and no lash wing.
    Doe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outfit {
    Dress,
    Hoodie,
    Sailor,
    /// Oversized hoodie over a pleated skirt (neck ribbon and chest logo come from the palette/accessories).
    OversizedHoodie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouthStyle {
    #[default]
    Smile,
    /// Tiny "w" cat mouth.
    Cat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShoeStyle {
    #[default]
    Plain,
    Sneaker,
}

/// Anchor on the animated skeleton that an accessory follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Attach {
    HeadTop,
    HeadLeft,
    HeadRight,
    Neck,
    Waist,
    /// Top of the socks, just under the skirt.
    Legs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessoryKind {
    Ribbon,
    Hairclip,
    CatEars,
    Scarf,
    Ahoge,
    Bow,
    /// Small cat-face hair clip.
    CatClip,
    /// Bow with long tails at the collar.
    NeckRibbon,
    /// Small bows on both socks.
    SockBows,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Accessory {
    pub kind: AccessoryKind,
    pub attach: Attach,
    pub color: Rgb,
    /// Offset in character units (1.0 = head radius) relative to the anchor.
    #[serde(default)]
    pub offset: [f32; 2],
    #[serde(default = "one")]
    pub scale: f32,
}

fn one() -> f32 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Palette {
    pub skin: Rgb,
    pub hair: Rgb,
    pub iris: Rgb,
    pub iris_accent: Rgb,
    pub outfit: Rgb,
    pub outfit_accent: Rgb,
    pub shoes: Rgb,
    pub blush: Rgb,
    pub outline: Rgb,
}

/// Body proportions; a classic chibi has a head about as big as the body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proportions {
    pub head_scale: f32,
    pub body_scale: f32,
    pub eye_scale: f32,
    pub hair_volume: f32,
}

impl Default for Proportions {
    fn default() -> Self {
        Self { head_scale: 1.0, body_scale: 1.0, eye_scale: 1.0, hair_volume: 1.0 }
    }
}

/// Rendering parameters a skin can tune (style, not identity).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderStyle {
    pub outline_width: f32,
    pub shading: f32,
    pub highlight: f32,
    pub secondary_motion: f32,
}

impl Default for RenderStyle {
    fn default() -> Self {
        Self { outline_width: 1.6, shading: 0.18, highlight: 0.5, secondary_motion: 1.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Appearance {
    pub palette: Palette,
    pub hair_style: HairStyle,
    pub eye_style: EyeStyle,
    pub outfit: Outfit,
    #[serde(default)]
    pub mouth_style: MouthStyle,
    #[serde(default)]
    pub shoe_style: ShoeStyle,
    #[serde(default)]
    pub accessories: Vec<Accessory>,
    #[serde(default)]
    pub proportions: Proportions,
    #[serde(default)]
    pub style: RenderStyle,
    /// Back-to-front draw order. Parts missing from the list are not drawn.
    #[serde(default = "default_layer_order")]
    pub layer_order: Vec<PartId>,
    /// Name of a built-in illustrated sprite. When set, the renderer draws the sprite
    /// (with whole-body motion) instead of the procedural vector parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprite: Option<String>,
}

pub fn default_layer_order() -> Vec<PartId> {
    PartId::ALL.to_vec()
}

impl Appearance {
    /// Stable 64-bit digest, used as a cache key for derived geometry.
    pub fn fingerprint(&self) -> u64 {
        // The serialized form is canonical: field order is fixed by the structs.
        let json = serde_json::to_string(self).unwrap_or_default();
        fnv1a(json.as_bytes())
    }

    /// Move `part` to a new position in the layer order (editor operation).
    pub fn move_layer(&mut self, part: PartId, new_index: usize) {
        if let Some(pos) = self.layer_order.iter().position(|p| *p == part) {
            let p = self.layer_order.remove(pos);
            let idx = new_index.min(self.layer_order.len());
            self.layer_order.insert(idx, p);
        }
    }
}

pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Static personality traits in `0..=1`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonalityDef {
    pub energetic: f32,
    pub playful: f32,
    pub calm: f32,
    pub gentle: f32,
    pub curious: f32,
    pub adaptive: f32,
}

impl Default for PersonalityDef {
    fn default() -> Self {
        Self { energetic: 0.6, playful: 0.6, calm: 0.5, gentle: 0.7, curious: 0.7, adaptive: 0.6 }
    }
}

pub const CHARACTER_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterDef {
    #[serde(default = "default_version")]
    pub format_version: u32,
    pub id: String,
    pub name: String,
    /// Name of the skin this character was derived from (informational).
    #[serde(default)]
    pub skin: String,
    pub appearance: Appearance,
    #[serde(default)]
    pub personality: PersonalityDef,
}

fn default_version() -> u32 {
    CHARACTER_FORMAT_VERSION
}
