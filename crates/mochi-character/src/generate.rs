//! Seeded procedural character generation.

use crate::color::Rgb;
use crate::model::*;
use crate::skin::find_skin;

/// Small deterministic PRNG (xorshift64*), shared by generation and tests.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in `0.0..1.0`.
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[(self.next_u64() % items.len() as u64) as usize]
    }
}

pub fn hsl(h: f32, s: f32, l: f32) -> Rgb {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let q = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgb(q(r), q(g), q(b))
}

/// Generate a pleasant, cohesive character from a seed. Same seed, same character.
pub fn generate(seed: u64) -> CharacterDef {
    let mut rng = Rng::new(seed);
    let mut a = find_skin("mochi").expect("builtin skin").appearance;

    let hair_h = rng.range(0.0, 360.0);
    let eye_h = hair_h + rng.range(90.0, 210.0);
    let outfit_h = hair_h + rng.range(150.0, 210.0);

    a.palette.skin = hsl(rng.range(18.0, 32.0), rng.range(0.7, 1.0), rng.range(0.84, 0.92));
    a.palette.hair = hsl(hair_h, rng.range(0.5, 0.8), rng.range(0.5, 0.7));
    a.palette.iris = hsl(eye_h, rng.range(0.55, 0.85), rng.range(0.5, 0.65));
    a.palette.iris_accent = a.palette.iris.lighten(0.7);
    a.palette.outfit = hsl(outfit_h, rng.range(0.3, 0.6), rng.range(0.82, 0.93));
    a.palette.outfit_accent = hsl(outfit_h + 20.0, rng.range(0.55, 0.8), rng.range(0.55, 0.68));
    a.palette.shoes = a.palette.outfit_accent.darken(0.45);
    a.palette.outline = a.palette.hair.darken(0.65);

    a.hair_style = rng.pick(&[HairStyle::Twintails, HairStyle::Bob, HairStyle::Ponytail, HairStyle::LongStraight]);
    a.eye_style = rng.pick(&[EyeStyle::Round, EyeStyle::Sparkle, EyeStyle::Sleepy]);
    a.outfit = rng.pick(&[Outfit::Dress, Outfit::Hoodie, Outfit::Sailor]);

    let accent = a.palette.outfit_accent;
    a.accessories.clear();
    match rng.pick(&[0u8, 1, 2, 3]) {
        0 => a.accessories.push(Accessory { kind: AccessoryKind::CatEars, attach: Attach::HeadTop, color: a.palette.hair, offset: [0.0; 2], scale: 1.0 }),
        1 => {
            for side in [Attach::HeadLeft, Attach::HeadRight] {
                a.accessories.push(Accessory { kind: AccessoryKind::Ribbon, attach: side, color: accent, offset: [0.0; 2], scale: 1.0 });
            }
        }
        2 => a.accessories.push(Accessory { kind: AccessoryKind::Bow, attach: Attach::HeadLeft, color: accent, offset: [0.0; 2], scale: 1.0 }),
        _ => a.accessories.push(Accessory { kind: AccessoryKind::Hairclip, attach: Attach::HeadRight, color: accent, offset: [0.0; 2], scale: 1.0 }),
    }
    if rng.f32() < 0.5 {
        a.accessories.push(Accessory { kind: AccessoryKind::Ahoge, attach: Attach::HeadTop, color: a.palette.hair, offset: [0.0; 2], scale: 1.0 });
    }
    if rng.f32() < 0.4 {
        a.accessories.push(Accessory { kind: AccessoryKind::Scarf, attach: Attach::Neck, color: accent, offset: [0.0; 2], scale: 1.0 });
    }

    a.proportions.eye_scale = rng.range(0.92, 1.1);
    a.proportions.hair_volume = rng.range(0.9, 1.12);

    CharacterDef {
        format_version: CHARACTER_FORMAT_VERSION,
        id: format!("gen-{seed:016x}"),
        name: format!("Mochi #{}", seed % 1000),
        skin: "generated".into(),
        appearance: a,
        personality: PersonalityDef {
            energetic: rng.range(0.3, 0.9),
            playful: rng.range(0.3, 0.9),
            calm: rng.range(0.3, 0.9),
            gentle: rng.range(0.4, 0.95),
            curious: rng.range(0.4, 0.95),
            adaptive: rng.range(0.4, 0.9),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic() {
        assert_eq!(generate(7), generate(7));
        assert_ne!(generate(7).appearance, generate(8).appearance);
    }

    #[test]
    fn rng_in_range() {
        let mut r = Rng::new(1);
        for _ in 0..1000 {
            let v = r.f32();
            assert!((0.0..1.0).contains(&v));
        }
    }

    #[test]
    fn hsl_primary_colours() {
        assert_eq!(hsl(0.0, 1.0, 0.5), Rgb(255, 0, 0));
        assert_eq!(hsl(120.0, 1.0, 0.5), Rgb(0, 255, 0));
    }
}
