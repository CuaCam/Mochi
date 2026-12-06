//! sRGB colour stored as `#rrggbb` in serialized data.

use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self(r, g, b)
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let s = s.strip_prefix('#')?;
        if s.len() != 6 || !s.is_ascii() {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Self((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// Linear blend towards `other`; `t` is clamped to `0..=1`.
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Rgb(f(self.0, other.0), f(self.1, other.1), f(self.2, other.2))
    }

    pub fn darken(self, amount: f32) -> Rgb {
        self.mix(Rgb(0, 0, 0), amount)
    }

    pub fn lighten(self, amount: f32) -> Rgb {
        self.mix(Rgb(255, 255, 255), amount)
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgb::from_hex(&s).ok_or_else(|| de::Error::custom(format!("invalid colour {s:?}, expected #rrggbb")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let c = Rgb::from_hex("#ff80a0").unwrap();
        assert_eq!(c, Rgb(255, 128, 160));
        assert_eq!(c.to_hex(), "#ff80a0");
    }

    #[test]
    fn rejects_bad_hex() {
        assert!(Rgb::from_hex("ff80a0").is_none());
        assert!(Rgb::from_hex("#ff80").is_none());
        assert!(Rgb::from_hex("#gg80a0").is_none());
        assert!(Rgb::from_hex("#é12345").is_none());
    }

    #[test]
    fn mix_clamps() {
        assert_eq!(Rgb(0, 0, 0).mix(Rgb(200, 100, 50), 2.0), Rgb(200, 100, 50));
        assert_eq!(Rgb(0, 0, 0).mix(Rgb(200, 100, 50), -1.0), Rgb(0, 0, 0));
    }
}
