//! Static geometry derived from an [`Appearance`]. Built once per appearance
//! fingerprint; drawing only applies transforms to these cached paths.
//!
//! Coordinate frames (units; the character stands 100 units tall):
//! * body space: origin at ground contact, +y down, hips pivot at (0,-17);
//! * head space: origin at the head centre, which sits at (0,-62) in body space.

use crate::draw::{path, Seg::*};
use mochi_character::{Appearance, HairStyle};
use tiny_skia::Path;

pub const CHARACTER_HEIGHT_UNITS: f32 = 100.0;
pub const HIP_PIVOT: (f32, f32) = (0.0, -30.0);
pub const HEAD_CENTER: (f32, f32) = (0.0, -76.0);
/// Torso and clothing are authored for short legs; this lifts them onto the long legs.
pub const BODY_LIFT: f32 = 13.0;
pub const NECK_IN_HEAD: (f32, f32) = (0.0, 26.0);
pub const SHOULDER_X: f32 = 9.5;
pub const SHOULDER_Y: f32 = -46.0;
pub const ARM_LEN: f32 = 15.0;
pub const HIP_X: f32 = 5.0;
pub const FOOT_X: f32 = 7.5;
pub const FOOT_Y: f32 = -3.5;

pub struct Tail {
    pub path: Path,
    /// Attachment point in head space; the tail swings about it.
    pub pivot: (f32, f32),
    pub side: f32,
    pub base_angle: f32,
}

pub struct Shapes {
    pub fingerprint: u64,
    pub head: Path,
    pub hair_cap: Path,
    pub tails: Vec<Tail>,
    pub hair_long_back: Option<Path>,
    pub hair_front: Path,
    pub hair_sheen: Path,
    pub torso: Path,
    pub skirt: Path,
    pub hood: Path,
    pub pocket: Path,
    pub collar: Path,
    pub bow_loop: Path,
    pub bow_tail: Path,
    pub cat_ear: Path,
    pub cat_ear_inner: Path,
    pub scarf_band: Path,
    pub scarf_tail: Path,
    pub ahoge: Path,
    pub clip_bar: Path,
    pub side_locks: Option<Path>,
    /// Bangs as overlapping tapered clumps (outer first, centre last).
    pub bangs: Vec<Path>,
    /// Solid hair over the forehead so no skin shows between the crown and the bangs.
    pub hair_cover: Option<Path>,
    /// Long side locks in head space with the side they hang on (-1 / 1), back to front.
    pub lock_clumps: Vec<(Path, f32)>,
    pub strands_front: Option<Path>,
    pub strands_back: Option<Path>,
    pub torso_big: Path,
    pub skirt_pleat: Path,
    pub ribbon_strap: Path,
}

pub fn build(a: &Appearance) -> Shapes {
    let vol = a.proportions.hair_volume;

    // Egg-shaped head, slightly pointed chin. Head scale is applied by the renderer transform.
    let head_right = vec![M(0.0, -27.0), C(16.0, -27.0, 29.0, -17.0, 29.0, -2.0), C(29.0, 13.0, 14.0, 27.0, 0.0, 27.0)];
    let head = {
        let mut s = head_right.clone();
        s.extend([C(-14.0, 27.0, -29.0, 13.0, -29.0, -2.0), C(-29.0, -17.0, -16.0, -27.0, 0.0, -27.0), Z]);
        path(&s)
    };

    let hair_cap = match a.hair_style {
        HairStyle::Bob => path(&[
            M(0.0, -33.0 * vol),
            C(22.0 * vol, -33.0 * vol, 36.0 * vol, -20.0, 36.0 * vol, -2.0),
            C(36.0 * vol, 12.0, 34.0 * vol, 22.0, 28.0 * vol, 26.0),
            Q(0.0, 30.0, -28.0 * vol, 26.0),
            C(-34.0 * vol, 22.0, -36.0 * vol, 12.0, -36.0 * vol, -2.0),
            C(-36.0 * vol, -20.0, -22.0 * vol, -33.0 * vol, 0.0, -33.0 * vol),
            Z,
        ]),
        _ => path(&[
            M(0.0, -33.0 * vol),
            C(21.0 * vol, -33.0 * vol, 33.0 * vol, -20.0, 33.0 * vol, -3.0),
            C(33.0 * vol, 8.0, 30.0 * vol, 14.0, 26.0 * vol, 16.0),
            Q(0.0, 20.0, -26.0 * vol, 16.0),
            C(-30.0 * vol, 14.0, -33.0 * vol, 8.0, -33.0 * vol, -3.0),
            C(-33.0 * vol, -20.0, -21.0 * vol, -33.0 * vol, 0.0, -33.0 * vol),
            Z,
        ]),
    };

    // A tapered lock hanging down from (0,0); used for twintails and ponytail.
    let lock = |len: f32, w: f32| {
        path(&[
            M(-w * 0.55, 0.0),
            C(-w * 1.2, len * 0.35, -w * 0.9, len * 0.7, 0.0, len),
            C(w * 0.9, len * 0.7, w * 1.2, len * 0.35, w * 0.55, 0.0),
            Z,
        ])
    };

    let mut tails = Vec::new();
    let mut hair_long_back = None;
    match a.hair_style {
        HairStyle::Twintails => {
            for side in [-1.0f32, 1.0] {
                tails.push(Tail { path: lock(46.0 * vol, 9.0 * vol), pivot: (side * 27.0 * vol, -10.0), side, base_angle: side * -0.16 });
            }
        }
        HairStyle::Ponytail => {
            tails.push(Tail { path: lock(50.0 * vol, 11.0 * vol), pivot: (21.0 * vol, -24.0), side: 1.0, base_angle: -0.45 });
        }
        HairStyle::LongStraight => {
            hair_long_back = Some(path(&[
                M(-31.0 * vol, -4.0),
                L(-34.0 * vol, 52.0),
                Q(0.0, 60.0, 34.0 * vol, 52.0),
                L(31.0 * vol, -4.0),
                Z,
            ]));
        }
        HairStyle::LongBlunt => {
            let mut v = vec![M(-31.0 * vol, -4.0), C(-35.0 * vol, 12.0, -36.0 * vol, 34.0, -34.0 * vol, 46.0)];
            let tips = [(-30.0f32, 55.0f32), (-19.0, 51.0), (-8.0, 57.0), (4.0, 52.0), (15.0, 58.0), (27.0, 52.0)];
            let mut px = -34.0 * vol;
            for (tx, ty) in tips {
                v.push(Q((px + tx * vol) * 0.5, ty + 1.0, tx * vol, ty));
                v.push(Q(tx * vol + 3.0, ty - 7.0, tx * vol + 5.5, 45.0));
                px = tx * vol + 5.5;
            }
            v.push(Q(33.0 * vol, 52.0, 34.0 * vol, 46.0));
            v.push(C(36.0 * vol, 34.0, 35.0 * vol, 12.0, 31.0 * vol, -4.0));
            v.push(Z);
            hair_long_back = Some(path(&v));
        }
        HairStyle::Bob => {}
    }

    // Fringe + side locks as one silhouette. Tips and notches give the hairline rhythm.
    let w = vol.max(0.9);
    let blunt = a.hair_style == HairStyle::LongBlunt;
    let hair_front = if blunt {
        // Straight, slightly wavy fringe that stops at the lash line.
        path(&[
            M(-31.0 * w, -2.0),
            C(-32.0 * w, -22.0, -21.0 * vol, -33.0 * vol, 0.0, -33.0 * vol),
            C(21.0 * vol, -33.0 * vol, 32.0 * w, -22.0, 31.0 * w, -2.0),
            Q(32.0 * w, 8.0, 29.0 * w, 14.0),
            Q(24.0 * w, 8.0, 22.0 * w, -1.5),
            Q(16.0, -0.5, 10.0, -2.5),
            Q(5.0, -1.5, 2.2, -5.5),
            Q(0.0, -7.0, -2.2, -5.5),
            Q(-5.0, -1.5, -10.0, -2.4),
            Q(-15.0, -0.6, -16.0, -2.0),
            Q(-19.0, -0.8, -22.0 * w, -1.5),
            Q(-24.0 * w, 8.0, -29.0 * w, 14.0),
            Q(-32.0 * w, 8.0, -31.0 * w, -2.0),
            Z,
        ])
    } else { path(&[
        M(-30.0 * w, -2.0),
        C(-31.0 * w, -22.0, -21.0 * vol, -33.0 * vol, 0.0, -33.0 * vol),
        C(21.0 * vol, -33.0 * vol, 31.0 * w, -22.0, 30.0 * w, -2.0),
        Q(31.0 * w, 9.0, 27.0 * w, 17.0),
        Q(23.0 * w, 11.0, 21.0 * w, -3.0),
        Q(19.0, -7.0, 16.5, -3.5),
        Q(15.0, 0.5, 12.5, 0.0),
        Q(10.0, -7.5, 7.5, -8.0),
        Q(5.5, 1.0, 2.0, 1.5),
        Q(-1.0, -7.5, -4.0, -8.0),
        Q(-6.5, 0.0, -10.0, 0.5),
        Q(-12.0, -7.0, -15.0, -5.5),
        Q(-17.5, 0.0, -19.5, -3.0),
        Q(-23.0 * w, 11.0, -27.0 * w, 17.0),
        Q(-31.0 * w, 9.0, -30.0 * w, -2.0),
        Z,
    ]) };
    let hair_cover = blunt.then(|| {
        path(&[M(-30.0 * w, -1.0), C(-31.0 * w, -22.0, -21.0 * vol, -33.0 * vol, 0.0, -33.0 * vol), C(21.0 * vol, -33.0 * vol, 31.0 * w, -22.0, 30.0 * w, -1.0), Q(0.0, 3.0, -30.0 * w, -1.0), Z])
    });
    let mut bangs = Vec::new();
    let mut lock_clumps = Vec::new();
    if blunt {
        let n = 13;
        let mid_i = (n / 2) as f32;
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|a, b| {
            let (xa, xb) = ((*a as f32 - mid_i).abs(), (*b as f32 - mid_i).abs());
            xb.partial_cmp(&xa).unwrap_or(std::cmp::Ordering::Equal)
        });
        for i in order {
            let t = i as f32 / (n - 1) as f32;
            let x = (-27.0 + 54.0 * t) * w;
            let top = -30.5 * (1.0 - (x / (33.0 * w)).powi(2)).max(0.05).sqrt() + 6.5;
            let tip = -1.8 + 1.1 * ((i as f32) * 2.3).sin() + (x.abs() / 30.0) * 1.5;
            let dx = x * 0.03 + if x.abs() < 3.0 { x.signum() * 1.6 } else { 0.0 };
            let hw = 5.2;
            let mid = top + (tip - top) * 0.5;
            bangs.push(path(&[
                M(x - hw, top),
                C(x - hw + 0.2, mid, x + dx - 2.6, tip - 3.0, x + dx - 1.6, tip - 0.2),
                Q(x + dx, tip + 1.0, x + dx + 1.6, tip - 0.2),
                C(x + dx + 2.6, tip - 3.0, x + hw + 0.2, mid, x + hw, top),
                Z,
            ]));
        }
        // (x0, top, tip x, tip y, width, bulge), outermost first so inner locks overlap them.
        for (x0, top, tx, ty, wd, bulge) in [(29.0f32, -4.0f32, 33.5f32, 49.0f32, 9.5f32, 6.0f32), (26.5, -6.0, 28.0, 36.0, 8.0, 3.5), (23.5, -8.0, 24.5, 45.0, 7.0, 2.0)] {
            for sg in [-1.0f32, 1.0] {
                let len = ty - top;
                lock_clumps.push((
                    path(&[
                        M(sg * (x0 - wd / 2.0) * w, top),
                        C(sg * (x0 - wd / 2.0 + bulge) * w, top + len * 0.35, sg * (tx - 1.8 + bulge * 0.2) * w, top + len * 0.78, sg * tx * w, ty),
                        C(sg * (tx + 1.6) * w, ty - len * 0.2, sg * (x0 + wd / 2.0 + bulge * 0.7) * w, top + len * 0.45, sg * (x0 + wd / 2.0) * w, top),
                        Z,
                    ]),
                    sg,
                ));
            }
        }
    }
    let side_locks = blunt.then(|| {
        let r = |sg: f32| {
            vec![
                M(sg * 25.0 * w, -4.0),
                C(sg * 30.0 * w, 8.0, sg * 33.0 * w, 24.0, sg * 32.0 * w, 38.0),
                Q(sg * 30.0 * w, 45.0, sg * 27.0 * w, 39.0),
                C(sg * 26.5 * w, 28.0, sg * 25.0 * w, 18.0, sg * 21.0 * w, 8.0),
                Z,
            ]
        };
        let mut v = r(1.0);
        v.extend(r(-1.0));
        path(&v)
    });
    let strands_front = blunt.then(|| {
        let mut v = Vec::new();
        for x in [-22.0f32, -15.0, -8.0, -2.0, 4.0, 10.0, 17.0, 23.0] {
            v.push(M(x * 0.8, -31.0));
            v.push(Q(x * 1.05, -17.0, x, -4.0));
        }
        path(&v)
    });
    let strands_back = blunt.then(|| {
        let mut v = Vec::new();
        for x in [-26.0f32, -19.0, -12.0, -6.0, 6.0, 12.0, 19.0, 26.0] {
            v.push(M(x, 4.0));
            v.push(Q(x * 1.0, 24.0, x * 0.98, 40.0));
        }
        path(&v)
    });
    let torso_big = path(&[
        M(-9.5, -36.0),
        Q(-13.5, -27.0, -13.5, -18.5),
        Q(0.0, -15.0, 13.5, -18.5),
        Q(13.5, -27.0, 9.5, -36.0),
        Q(0.0, -39.5, -9.5, -36.0),
        Z,
    ]);
    // Pleated mini skirt with a scalloped hem.
    let skirt_pleat = path(&[
        M(-11.5, -22.0),
        Q(0.0, -20.0, 11.5, -22.0),
        Q(17.0, -18.0, 18.5, -14.0),
        Q(14.0, -12.0, 9.5, -13.5),
        Q(4.7, -11.5, 0.0, -13.3),
        Q(-4.7, -11.5, -9.5, -13.5),
        Q(-14.0, -12.0, -18.5, -14.0),
        Q(-17.0, -17.0, -11.5, -22.0),
        Z,
    ]);
    let ribbon_strap = path(&[M(-1.3, 0.0), L(-2.4, 15.0), L(-0.5, 13.0), L(1.0, 15.5), L(1.4, 0.0), Z]);
    let hair_sheen = if blunt {
        path(&[M(-23.0, -20.0), Q(-17.0, -29.0, -6.0, -29.5), M(6.0, -29.5), Q(17.0, -29.0, 23.0, -20.0)])
    } else {
        path(&[M(-17.0, -23.0), Q(0.0, -30.0, 17.0, -23.0)])
    };

    let torso = path(&[
        M(-8.0, -36.0),
        Q(-9.5, -26.0, -11.5, -17.0),
        Q(0.0, -13.5, 11.5, -17.0),
        Q(9.5, -26.0, 8.0, -36.0),
        Q(0.0, -39.0, -8.0, -36.0),
        Z,
    ]);
    // Flared skirt; hem sway is a shear applied at draw time.
    let skirt = path(&[
        M(-11.5, -22.0),
        Q(0.0, -20.0, 11.5, -22.0),
        Q(16.0, -17.0, 18.0, -10.5),
        Q(0.0, -7.5, -18.0, -10.5),
        Q(-16.0, -17.0, -11.5, -22.0),
        Z,
    ]);
    let hood = path(&[M(-11.0, -37.0), Q(-14.0, -30.0, -12.0, -26.0), Q(0.0, -23.0, 12.0, -26.0), Q(14.0, -30.0, 11.0, -37.0), Q(0.0, -41.0, -11.0, -37.0), Z]);
    let pocket = path(&[M(-6.5, -26.0), L(6.5, -26.0), L(8.0, -19.0), Q(0.0, -17.0, -8.0, -19.0), Z]);
    let collar = path(&[M(-8.5, -36.5), L(0.0, -25.0), L(8.5, -36.5), L(11.0, -31.5), L(0.0, -22.5), L(-11.0, -31.5), Z]);

    let bow_loop = path(&[M(0.0, 0.0), C(-5.0, -6.5, -11.5, -5.5, -10.5, 0.0), C(-11.5, 5.5, -5.0, 6.5, 0.0, 0.0), Z]);
    let bow_tail = path(&[M(0.0, 0.0), L(-3.5, 9.0), L(0.0, 7.0), L(3.5, 9.0), Z]);
    let cat_ear = path(&[M(-8.0, 2.0), L(-3.5, -15.0), L(9.0, -1.0), Z]);
    let cat_ear_inner = path(&[M(-5.2, 0.0), L(-3.0, -9.5), L(4.8, -1.0), Z]);
    let scarf_band = path(&[M(-11.5, -37.5), Q(0.0, -29.5, 11.5, -37.5), L(11.0, -33.0), Q(0.0, -25.0, -11.0, -33.0), Z]);
    let scarf_tail = path(&[M(-3.0, 0.0), L(3.0, 0.0), L(3.5, 14.0), L(0.0, 12.0), L(-3.5, 14.0), Z]);
    let ahoge = path(&[M(0.0, 0.0), C(-3.0, -8.0, 6.0, -10.0, 4.0, -17.0), Q(3.0, -19.5, 0.5, -19.0)]);
    let clip_bar = path(&[M(-4.5, -1.0), L(4.5, -1.0), L(4.5, 1.0), L(-4.5, 1.0), Z]);

    Shapes {
        fingerprint: a.fingerprint(),
        head,
        hair_cap,
        tails,
        hair_long_back,
        hair_front,
        hair_sheen,
        torso,
        skirt,
        hood,
        pocket,
        collar,
        bow_loop,
        bow_tail,
        cat_ear,
        cat_ear_inner,
        scarf_band,
        scarf_tail,
        ahoge,
        clip_bar,
        side_locks,
        bangs,
        hair_cover,
        lock_clumps,
        strands_front,
        strands_back,
        torso_big,
        skirt_pleat,
        ribbon_strap,
    }
}
