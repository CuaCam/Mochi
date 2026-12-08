//! Drawing of individual parts. Each function draws one [`PartId`] given the
//! frame transforms prepared by the renderer.

use crate::draw::*;
use crate::shapes::*;
use mochi_anim::Frame;
use mochi_character::{Accessory, AccessoryKind, Appearance, Attach, EyeStyle, MouthStyle, Outfit, Rgb, ShoeStyle};
use tiny_skia::*;

/// Transforms and per-frame constants shared by all parts.
pub struct Rig {
    pub body: Transform,
    /// Body transform lifted so the torso sits on the longer legs.
    pub up: Transform,
    /// Body transform with root-bob compensation so feet stay planted.
    pub feet: Transform,
    pub head: Transform,
    pub comp: f32,
    pub ow: f32,
}

fn sh_bow() -> (Path,) {
    (path(&[Seg::M(0.0, 0.0), Seg::C(-5.0, -6.5, -11.5, -5.5, -10.5, 0.0), Seg::C(-11.5, 5.5, -5.0, 6.5, 0.0, 0.0), Seg::Z]),)
}

fn rot_about(ts: Transform, angle: f32, cx: f32, cy: f32) -> Transform {
    ts.pre_rotate_at(angle.to_degrees(), cx, cy)
}

pub fn hair_back(pm: &mut Pixmap, a: &Appearance, sh: &Shapes, f: &Frame, rig: &Rig) {
    let pal = &a.palette;
    let dark = pal.hair.darken(0.28);
    let sm = a.style.secondary_motion;
    if let Some(back) = &sh.hair_long_back {
        let pivot = HEAD_CENTER;
        let ts = rot_about(rig.head, f.secondary.hair_back * 0.5 * sm, pivot.0, pivot.1 - 10.0);
        fill_vgrad(pm, back, ts, pal.hair, dark, 0.0, 55.0);
        stroke(pm, back, ts, pal.outline, rig.ow, 1.0);
        if let Some(st) = &sh.strands_back {
            stroke(pm, st, ts, pal.hair.lighten(0.22), 0.7, 0.35);
            stroke(pm, st, ts.pre_translate(1.2, 0.0), dark.darken(0.2), 0.6, 0.4);
        }
    }
    for t in &sh.tails {
        let sp = if t.side < 0.0 { f.secondary.hair_l } else { f.secondary.hair_r };
        let ts = rig.head.pre_translate(t.pivot.0, t.pivot.1).pre_rotate_at((t.base_angle + sp * sm).to_degrees(), 0.0, 0.0);
        fill_vgrad(pm, &t.path, ts, pal.hair, dark, 0.0, 48.0);
        stroke(pm, &t.path, ts, pal.outline, rig.ow, 1.0);
    }
    fill_vgrad(pm, &sh.hair_cap, rig.head, pal.hair, dark, -30.0, 18.0);
    stroke(pm, &sh.hair_cap, rig.head, pal.outline, rig.ow, 1.0);
}

pub fn legs(pm: &mut Pixmap, a: &Appearance, f: &Frame, rig: &Rig) {
    let pose = &f.pose;
    let sock = a.palette.outfit.lighten(0.5);
    for (side, foot) in [(-1.0f32, pose.foot_l), (1.0, pose.foot_r)] {
        let hip = (side * HIP_X, HIP_PIVOT.1);
        let fx = side * (FOOT_X + foot[0] * 100.0);
        let fy = FOOT_Y - foot[1] * 100.0 + rig.comp;
        let ankle = (fx, fy);
        let knee_t = 0.5;
        let knee = (hip.0 + (ankle.0 - hip.0) * knee_t, hip.1 + (ankle.1 - hip.1) * knee_t);
        limb(pm, hip, ankle, rig.feet, 5.6, a.palette.skin, a.palette.outline, rig.ow);
        // Knee socks give the legs colour and read well at small sizes.
        let p = line(knee.0, knee.1, ankle.0, ankle.1);
        stroke(pm, &p, rig.feet, sock, 5.6, 1.0);
        if a.outfit != Outfit::OversizedHoodie {
            let band = line(knee.0, knee.1, knee.0 + (ankle.0 - knee.0) * 0.12, knee.1 + (ankle.1 - knee.1) * 0.12);
            stroke(pm, &band, rig.feet, a.palette.outfit_accent, 5.8, 1.0);
        }
        for acc in a.accessories.iter().filter(|x| x.kind == AccessoryKind::SockBows) {
            let ts = rig.feet.pre_translate(hip.0 + (ankle.0 - hip.0) * 0.7 + side * 3.0, hip.1 + (ankle.1 - hip.1) * 0.7).pre_scale(0.3 * acc.scale, 0.3 * acc.scale);
            for s in [-1.0f32, 1.0] {
                shape(pm, &sh_bow().0, ts.pre_scale(s, 1.0), acc.color, a.palette.outline, rig.ow * 1.3);
            }
        }
    }
}

pub fn feet(pm: &mut Pixmap, a: &Appearance, f: &Frame, rig: &Rig) {
    let pose = &f.pose;
    let shoe = a.palette.shoes;
    for (side, foot) in [(-1.0f32, pose.foot_l), (1.0, pose.foot_r)] {
        let x = side * (FOOT_X + foot[0] * 100.0 + 1.5);
        let y = FOOT_Y - foot[1] * 100.0 + rig.comp + 0.8;
        if a.shoe_style == ShoeStyle::Sneaker {
            let sole = ellipse(x + side * 0.6, y + 1.5, 7.6, 2.5);
            shape(pm, &sole, rig.feet, Rgb(236, 230, 236), a.palette.outline, rig.ow);
            let upper = ellipse(x, y - 0.4, 6.9, 4.1);
            shape(pm, &upper, rig.feet, shoe, a.palette.outline, rig.ow);
            let cap = ellipse(x + side * 2.6, y + 0.2, 3.2, 2.5);
            fill(pm, &cap, rig.feet, shoe.darken(0.06), 1.0);
            let lace = line(x - side * 2.0, y - 3.0, x + side * 0.8, y - 1.6);
            stroke(pm, &lace, rig.feet, a.palette.outline, 0.6, 0.7);
            continue;
        }
        let e = ellipse(x, y, 6.4, 3.5);
        shape(pm, &e, rig.feet, shoe, a.palette.outline, rig.ow);
        let toe = ellipse(x + side * 2.0, y - 0.7, 2.4, 1.2);
        fill(pm, &toe, rig.feet, shoe.lighten(0.35), 0.9);
    }
}

pub fn torso(pm: &mut Pixmap, a: &Appearance, sh: &Shapes, rig: &Rig) {
    let base = match a.outfit {
        Outfit::Dress => a.palette.outfit_accent,
        _ => a.palette.outfit,
    };
    let t = if a.outfit == Outfit::OversizedHoodie { &sh.torso_big } else { &sh.torso };
    fill_vgrad(pm, t, rig.up, base, base.darken(a.style.shading), -38.0, -14.0);
    stroke(pm, t, rig.up, a.palette.outline, rig.ow, 1.0);
}

/// Outfit details plus neck/waist accessories.
pub fn clothing(pm: &mut Pixmap, a: &Appearance, sh: &Shapes, f: &Frame, rig: &Rig) {
    let pal = &a.palette;
    let sk = a.style.secondary_motion;
    // Shear the skirt about the waist so the hem lags behind body motion.
    let k = f.secondary.skirt * 0.35 * sk;
    let skirt_ts = rig.up.pre_concat(Transform::from_row(1.0, 0.0, k, 1.0, -k * -22.0, 0.0));
    match a.outfit {
        Outfit::Sailor => {
            fill_vgrad(pm, &sh.skirt, skirt_ts, pal.outfit_accent, pal.outfit_accent.darken(0.2), -22.0, -8.0);
            stroke(pm, &sh.skirt, skirt_ts, pal.outline, rig.ow, 1.0);
            // Pleats.
            for x in [-8.0f32, -2.7, 2.7, 8.0] {
                let p = line(x * 0.8, -20.5, x * 1.35, -9.5);
                stroke(pm, &p, skirt_ts, pal.outfit_accent.darken(0.3), 0.7, 0.7);
            }
            fill(pm, &sh.collar, rig.up, pal.outfit_accent, 1.0);
            stroke(pm, &sh.collar, rig.up, pal.outline, rig.ow * 0.8, 1.0);
            // Neck ribbon.
            let ribbon = rig.up.pre_translate(0.0, -27.0);
            for s in [-1.0f32, 1.0] {
                let ts = ribbon.pre_scale(s * 0.55, 0.55);
                shape(pm, &sh.bow_loop, ts, pal.outfit_accent.lighten(0.2), pal.outline, rig.ow * 1.4);
            }
        }
        Outfit::Dress => {
            fill_vgrad(pm, &sh.skirt, skirt_ts, pal.outfit, pal.outfit.darken(0.18), -22.0, -8.0);
            stroke(pm, &sh.skirt, skirt_ts, pal.outline, rig.ow, 1.0);
            let hem = line(-17.0, -10.8, 17.0, -10.8);
            stroke(pm, &hem, skirt_ts, pal.outfit_accent, 1.6, 0.9);
            let belt = line(-10.8, -21.5, 10.8, -21.5);
            stroke(pm, &belt, rig.up, pal.outfit, 2.4, 1.0);
            let ts = rig.up.pre_translate(0.0, -21.5).pre_scale(0.5, 0.5);
            for s in [-1.0f32, 1.0] {
                shape(pm, &sh.bow_loop, ts.pre_scale(s, 1.0), pal.outfit_accent.lighten(0.15), pal.outline, rig.ow * 1.6);
            }
        }
        Outfit::OversizedHoodie => {
            fill_vgrad(pm, &sh.skirt_pleat, skirt_ts, pal.outfit_accent.lighten(0.08), pal.outfit_accent.darken(0.12), -22.0, -8.0);
            stroke(pm, &sh.skirt_pleat, skirt_ts, pal.outline, rig.ow, 1.0);
            for x in [-9.0f32, -4.5, 0.0, 4.5, 9.0] {
                let p = line(x * 0.8, -19.5, x * 1.8, -13.8);
                stroke(pm, &p, skirt_ts, pal.outfit_accent.lighten(0.25), 0.6, 0.45);
            }
            // The hoodie body hangs over the skirt waist.
            fill_vgrad(pm, &sh.torso_big, rig.up, pal.outfit, pal.outfit.darken(a.style.shading), -38.0, -14.0);
            stroke(pm, &sh.torso_big, rig.up, pal.outline, rig.ow, 1.0);
            let hem = line(-12.6, -19.2, 12.6, -19.2);
            stroke(pm, &hem, rig.up, pal.outfit.darken(0.1), 1.8, 0.8);
            shape(pm, &sh.hood, rig.up, pal.outfit.darken(0.05), pal.outline, rig.ow);
            let inner = line(-9.0, -35.5, 9.0, -35.5);
            stroke(pm, &inner, rig.up, pal.outfit.darken(0.28), 1.6, 0.6);
            // Cat logo on the chest.
            let (lx, ly) = (5.2, -26.0);
            let face = ellipse(lx, ly, 2.4, 2.1);
            fill(pm, &face, rig.up, pal.outline, 1.0);
            for s in [-1.0f32, 1.0] {
                let ear = path(&[Seg::M(lx + s * 0.8, ly - 1.4), Seg::L(lx + s * 2.2, ly - 3.3), Seg::L(lx + s * 2.6, ly - 0.6), Seg::Z]);
                fill(pm, &ear, rig.up, pal.outline, 1.0);
            }
            for s in [-1.0f32, 1.0] {
                let e = ellipse(lx + s * 0.9, ly - 0.2, 0.35, 0.35);
                fill(pm, &e, rig.up, Rgb(255, 255, 255), 1.0);
            }
        }
        Outfit::Hoodie => {
            // Hood hangs behind the neck; torso is drawn earlier so draw hood under the face later.
            fill(pm, &sh.hood, rig.up, pal.outfit_accent, 1.0);
            stroke(pm, &sh.hood, rig.up, pal.outline, rig.ow, 1.0);
            shape(pm, &sh.pocket, rig.up, pal.outfit.darken(0.08), pal.outline, rig.ow * 0.8);
            for x in [-3.0f32, 3.0] {
                let p = line(x, -35.0, x * 1.1, -28.0);
                stroke(pm, &p, rig.up, pal.outfit.lighten(0.5), 1.0, 1.0);
            }
            let hem = line(-11.0, -17.5, 11.0, -17.5);
            stroke(pm, &hem, rig.up, pal.outfit_accent, 2.2, 1.0);
        }
    }
    for acc in a.accessories.iter().filter(|x| matches!(x.attach, Attach::Neck | Attach::Waist)) {
        draw_body_accessory(pm, acc, sh, f, rig, a);
    }
}

fn draw_body_accessory(pm: &mut Pixmap, acc: &Accessory, sh: &Shapes, f: &Frame, rig: &Rig, a: &Appearance) {
    let ow = rig.ow;
    let sm = a.style.secondary_motion;
    let (ax, ay) = match acc.attach {
        Attach::Neck => (0.0, 0.0),
        _ => (0.0, 14.0),
    };
    let o = (acc.offset[0] * 10.0, acc.offset[1] * 10.0);
    match acc.kind {
        AccessoryKind::Scarf => {
            shape(pm, &sh.scarf_band, rig.up.pre_translate(ax + o.0, ay + o.1).pre_scale(acc.scale, acc.scale), acc.color, a.palette.outline, ow);
            let ts = rig.up.pre_translate(7.0 + o.0, -31.5 + o.1).pre_rotate_at((-0.05 + f.secondary.scarf * sm).to_degrees(), 0.0, 0.0).pre_scale(acc.scale, acc.scale);
            shape(pm, &sh.scarf_tail, ts, acc.color.darken(0.1), a.palette.outline, ow);
        }
        AccessoryKind::NeckRibbon => {
            let sway = f.secondary.scarf * sm * 0.6;
            let base = rig.up.pre_translate(o.0, -30.5 + o.1).pre_scale(acc.scale, acc.scale);
            for (s, ang) in [(-1.0f32, 0.16f32), (1.0, -0.12)] {
                let ts = base.pre_translate(s * 0.6, 0.6).pre_rotate_at((ang + sway * s).to_degrees(), 0.0, 0.0);
                shape(pm, &sh.ribbon_strap, ts, acc.color, a.palette.outline, ow * 0.5);
            }
            for s in [-1.0f32, 1.0] {
                shape(pm, &sh.bow_loop, base.pre_scale(s * 0.42, 0.42), acc.color, a.palette.outline, ow * 1.2);
            }
            let knot = ellipse(0.0, 0.0, 1.5, 1.5);
            shape(pm, &knot, base, acc.color.lighten(0.1), a.palette.outline, ow * 0.5);
        }
        AccessoryKind::CatClip | AccessoryKind::SockBows => {}
        _ => {
            let ts = rig.up.pre_translate(-ax * 0.0 + o.0, -21.0 + o.1).pre_scale(acc.scale * 0.6, acc.scale * 0.6);
            for s in [-1.0f32, 1.0] {
                shape(pm, &sh.bow_loop, ts.pre_scale(s, 1.0), acc.color, a.palette.outline, ow * 1.6);
            }
        }
    }
}

pub fn arms(pm: &mut Pixmap, a: &Appearance, f: &Frame, rig: &Rig) {
    let pal = &a.palette;
    let big = a.outfit == Outfit::OversizedHoodie;
    let long_sleeve = big || matches!(a.outfit, Outfit::Hoodie);
    let sw = if big { 9.0 } else { 7.2 };
    for (side, ang) in [(-1.0f32, f.pose.arm_l), (1.0, f.pose.arm_r)] {
        let (from, to) = arm_points(side, ang, f.pose.arm_reach);
        limb(pm, from, to, rig.body, 5.4, pal.skin, pal.outline, rig.ow);
        let t = if long_sleeve { 1.0 } else { 0.45 };
        let sleeve_end = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        limb(pm, from, sleeve_end, rig.body, sw, pal.outfit, pal.outline, rig.ow);
        if long_sleeve {
            let cuff = (from.0 + (to.0 - from.0) * 0.9, from.1 + (to.1 - from.1) * 0.9);
            let cc = if big { pal.outfit.darken(0.07) } else { pal.outfit_accent };
            limb(pm, cuff, to, rig.body, sw, cc, pal.outline, rig.ow);
        }
    }
}

fn arm_points(side: f32, ang: f32, reach: f32) -> ((f32, f32), (f32, f32)) {
    let from = (side * SHOULDER_X, SHOULDER_Y);
    let len = ARM_LEN * reach;
    // Angle 0 hangs down; positive swings outward and up.
    let dir = (side * ang.sin(), ang.cos());
    (from, (from.0 + dir.0 * len, from.1 + dir.1 * len))
}

pub fn hands(pm: &mut Pixmap, a: &Appearance, f: &Frame, rig: &Rig) {
    let big = a.outfit == Outfit::OversizedHoodie;
    let long_sleeve = big || matches!(a.outfit, Outfit::Hoodie);
    let col = if big { a.palette.outfit.darken(0.04) } else if long_sleeve { a.palette.outfit_accent } else { a.palette.skin };
    for (side, ang) in [(-1.0f32, f.pose.arm_l), (1.0, f.pose.arm_r)] {
        let (_, to) = arm_points(side, ang, f.pose.arm_reach);
        let c = ellipse(to.0, to.1, if big { 4.6 } else { 3.9 }, if big { 4.4 } else { 3.9 });
        shape(pm, &c, rig.body, col, a.palette.outline, rig.ow);
    }
}

pub fn head(pm: &mut Pixmap, a: &Appearance, sh: &Shapes, rig: &Rig) {
    let pal = &a.palette;
    fill_vgrad(pm, &sh.head, rig.head, pal.skin.lighten(0.05), pal.skin.darken(a.style.shading * 0.7), -27.0, 27.0);
    stroke(pm, &sh.head, rig.head, pal.outline, rig.ow, 1.0);
}

/// Cheeks, nose and the soft shadow cast by the fringe.
pub fn face(pm: &mut Pixmap, a: &Appearance, f: &Frame, rig: &Rig) {
    let pal = &a.palette;
    let shadow = ellipse(0.0, -4.0, 24.0, 7.0);
    fill(pm, &shadow, rig.head, pal.skin.mix(pal.blush, 0.4).darken(0.12), 0.12);
    let strength = (0.28 + 0.6 * f.pose.blush).min(1.0);
    for s in [-1.0f32, 1.0] {
        let b = ellipse(s * 17.5, 14.5, 6.0, 3.3);
        fill(pm, &b, rig.head, pal.blush, strength);
        for i in 0..3 {
            let x = s * (15.0 + i as f32 * 2.3);
            let l = line(x - 0.9, 15.8, x + 0.6, 13.2);
            stroke(pm, &l, rig.head, pal.blush.darken(0.12), 0.6, strength * 0.9);
        }
    }
    let nose = path(&[Seg::M(-1.2, 11.0), Seg::Q(0.0, 12.2, 1.2, 11.0)]);
    stroke(pm, &nose, rig.head, pal.skin.darken(0.35), 0.9, 0.8);
}

/// Large glossy eye: dark ball, radial iris, lid shadow, layered highlights and a thick upper lash.
fn doe_eye(pm: &mut Pixmap, a: &Appearance, f: &Frame, rig: &Rig, s: f32, c: (f32, f32), r: (f32, f32)) {
    let pal = &a.palette;
    let (cx, cy) = c;
    let (rx, h) = r;
    let ink = pal.outline.darken(0.55);
    let ball = ellipse(cx, cy, rx, h);
    fill(pm, &ball, rig.head, ink, 1.0);
    let lx = f.pose.look[0] * 1.6 * s.abs();
    let ly = f.pose.look[1] * 1.6;
    let (ix, iy) = (cx + lx, cy + ly + h * 0.1);
    let iris = ellipse(ix, iy, rx * 0.93, h * 0.93);
    fill_rgrad(pm, &iris, rig.head, (ix, iy + h * 0.3), h * 1.0, pal.iris_accent.lighten(0.1), pal.iris.darken(0.1), 1.0);
    // Ring of darker colour at the rim keeps the iris edge crisp.
    stroke(pm, &iris, rig.head, ink, 0.8, 0.55);
    let pupil = ellipse(ix, iy - h * 0.02, rx * 0.36, h * 0.42);
    fill(pm, &pupil, rig.head, ink, 0.92);
    // Shadow cast by the upper lid.
    let lid = ellipse(cx, cy - h * 0.05, rx, h);
    fill_vfade(pm, &lid, rig.head, ink, 0.85, 0.0, cy - h, cy + h * 0.15);
    // Soft crescent of light at the bottom.
    let rim = path(&[Seg::M(ix - rx * 0.6, iy + h * 0.62), Seg::Q(ix, iy + h * 0.98, ix + rx * 0.6, iy + h * 0.62)]);
    stroke(pm, &rim, rig.head, pal.iris_accent.lighten(0.4), 1.3, 0.35);
    // Highlights.
    let hi = a.style.highlight;
    let big = ellipse(ix - rx * 0.3, iy - h * 0.4, rx * 0.36, rx * 0.34);
    fill(pm, &big, rig.head, Rgb(255, 255, 255), 0.85 + 0.15 * hi);
    let small = ellipse(ix + rx * 0.36, iy + h * 0.36, rx * 0.17, rx * 0.17);
    fill(pm, &small, rig.head, Rgb(255, 255, 255), 0.8);
    let tiny = ellipse(ix + rx * 0.5, iy - h * 0.15, rx * 0.09, rx * 0.09);
    fill(pm, &tiny, rig.head, Rgb(255, 255, 255), 0.6);
    // Thick upper lash with a flick at the outer corner, plus a fine lid crease above.
    let top = path(&[Seg::M(cx - rx * 1.03, cy + h * 0.15), Seg::C(cx - rx * 1.05, cy - h * 1.2, cx + rx * 1.05, cy - h * 1.2, cx + rx * 1.03, cy + h * 0.15)]);
    stroke(pm, &top, rig.head, ink, 2.3, 1.0);
    let outer = path(&[Seg::M(cx + s * rx * 0.55, cy - h * 1.0), Seg::Q(cx + s * rx * 1.2, cy - h * 0.95, cx + s * rx * 1.12, cy - h * 0.2)]);
    stroke(pm, &outer, rig.head, ink, 1.3, 1.0);
    let flick = line(cx + s * rx * 1.08, cy - h * 0.55, cx + s * (rx + 2.0), cy - h * 0.35);
    stroke(pm, &flick, rig.head, ink, 1.0, 1.0);
    let crease = path(&[Seg::M(cx - rx * 0.75, cy - h * 1.08), Seg::Q(cx, cy - h * 1.42, cx + rx * 0.8, cy - h * 1.1)]);
    stroke(pm, &crease, rig.head, pal.skin.darken(0.35), 0.5, 0.5);
}

pub fn eyes(pm: &mut Pixmap, a: &Appearance, f: &Frame, rig: &Rig) {
    let pal = &a.palette;
    let scale = a.proportions.eye_scale;
    for (s, open) in [(-1.0f32, f.pose.eye_open_l), (1.0, f.pose.eye_open_r)] {
        let cx = s * if a.eye_style == EyeStyle::Doe { 11.0 } else { 12.8 };
        let cy = if a.eye_style == EyeStyle::Doe { 4.5 } else { 7.0 };
        let doe0 = a.eye_style == EyeStyle::Doe;
        let rx = if doe0 { 7.2 } else { 8.8 } * scale;
        let mut ry = if doe0 { 10.4 } else { 11.0 } * scale;
        let (mut cy, mut open) = (cy, open);
        if a.eye_style == EyeStyle::Sleepy {
            ry *= 0.78;
            cy += 1.2;
            open = open.min(0.95);
        }
        if open < 0.14 {
            // Closed eye: a gentle arc plus a lash flick.
            let p = path(&[Seg::M(cx - rx * 0.9, cy + 2.0), Seg::Q(cx, cy + 6.0, cx + rx * 0.9, cy + 2.0)]);
            stroke(pm, &p, rig.head, pal.outline, 2.2, 1.0);
            let flick = line(cx + s * rx * 0.9, cy + 2.0, cx + s * (rx + 2.0), cy);
            stroke(pm, &flick, rig.head, pal.outline, 1.6, 1.0);
            continue;
        }
        let h = ry * open.min(1.15);
        if a.eye_style == EyeStyle::Doe {
            doe_eye(pm, a, f, rig, s, (cx, cy), (rx, h));
            continue;
        }
        let doe = a.eye_style == EyeStyle::Doe;
        if !doe {
            let sclera = ellipse(cx, cy, rx, h);
            fill_vgrad(pm, &sclera, rig.head, Rgb(236, 238, 250), Rgb(255, 255, 255), cy - h, cy + h);
        }

        let lx = f.pose.look[0] * 2.4 * s.abs();
        let ly = f.pose.look[1] * 2.2;
        let ix = cx + lx;
        let iy = cy + ly + 0.6;
        let k = if doe { 1.0 } else { 0.84 };
        let iris = ellipse(ix, iy, rx * k, h * (k + 0.06).min(1.0));
        if doe {
            fill_vgrad(pm, &iris, rig.head, pal.iris.darken(0.2), pal.iris.lighten(0.22), iy - h, iy + h);
        } else {
            fill_vgrad(pm, &iris, rig.head, pal.iris.darken(0.45), pal.iris.lighten(0.08), iy - h * 0.9, iy + h * 0.9);
        }
        let glow = ellipse(ix, iy + h * 0.42, rx * 0.6, h * 0.34);
        fill(pm, &glow, rig.head, pal.iris_accent, 0.7);
        let pupil = ellipse(ix, iy - h * 0.04, rx * 0.38, h * 0.46);
        fill(pm, &pupil, rig.head, pal.outline.darken(0.5), 1.0);

        let hi = a.style.highlight;
        let hr = if doe { 0.4 } else { 0.3 };
        let big = ellipse(ix - rx * 0.3, iy - h * 0.42, rx * hr, rx * hr * 0.95);
        fill(pm, &big, rig.head, Rgb(255, 255, 255), if doe { 1.0 } else { 0.55 + 0.45 * hi });
        let small = ellipse(ix + rx * 0.34, iy + h * 0.3, rx * 0.14, rx * 0.14);
        fill(pm, &small, rig.head, Rgb(255, 255, 255), if doe { 1.0 } else { 0.5 + 0.5 * hi });
        if a.eye_style == EyeStyle::Sparkle {
            let (sx, sy, r) = (ix + rx * 0.05, iy + h * 0.52, rx * 0.2);
            let star = path(&[
                Seg::M(sx, sy - r), Seg::Q(sx, sy, sx + r, sy), Seg::Q(sx, sy, sx, sy + r),
                Seg::Q(sx, sy, sx - r, sy), Seg::Q(sx, sy, sx, sy - r), Seg::Z,
            ]);
            fill(pm, &star, rig.head, Rgb(255, 255, 255), 0.9);
        }

        // Heavy upper lash line with an outer wing; this is what sells the anime look.
        let top = path(&[Seg::M(cx - rx * 1.02, cy + 1.0), Seg::C(cx - rx * 1.05, cy - h * 1.22, cx + rx * 1.05, cy - h * 1.22, cx + rx * 1.02, cy + 1.0)]);
        stroke(pm, &top, rig.head, pal.outline, if doe { 1.8 } else { 2.7 }, 1.0);
        if !doe {
            let wing = line(cx + s * rx * 1.0, cy - 0.5, cx + s * (rx + 2.6), cy - 3.0);
            stroke(pm, &wing, rig.head, pal.outline, 1.9, 1.0);
        }
        let lower = path(&[Seg::M(cx - rx * 0.8, cy + h * 0.78), Seg::Q(cx, cy + h * 1.08, cx + rx * 0.8, cy + h * 0.78)]);
        if !doe {
            stroke(pm, &lower, rig.head, pal.outline, 0.7, 0.55);
        }
    }
}

pub fn eyebrows(pm: &mut Pixmap, a: &Appearance, f: &Frame, rig: &Rig) {
    let col = a.palette.hair.darken(0.45);
    for (s, h) in [(-1.0f32, f.pose.brow_l), (1.0, f.pose.brow_r)] {
        let cx = s * 12.8;
        let cy = -7.2 - h * 3.2;
        let theta = s * f.pose.brow_tilt * 0.45;
        let ts = rig.head.pre_translate(cx, cy).pre_rotate_at(theta.to_degrees(), 0.0, 0.0);
        let p = path(&[Seg::M(-4.2, 0.8), Seg::Q(0.0, -1.2, 4.2, 0.8)]);
        stroke(pm, &p, ts, col, 1.6, 0.95);
    }
}

pub fn mouth(pm: &mut Pixmap, a: &Appearance, f: &Frame, rig: &Rig) {
    let pal = &a.palette;
    let (open, smile) = (f.pose.mouth_open, f.pose.mouth_smile);
    let y = if a.mouth_style == MouthStyle::Cat { 17.0 } else { 18.0 };
    if open > 0.12 {
        let w = 2.6 + open * 2.6 + smile.max(0.0) * 1.2;
        let h = 0.9 + open * 5.4;
        let m = ellipse(0.0, y + h * 0.5, w, h);
        fill(pm, &m, rig.head, Rgb(122, 36, 56), 1.0);
        let tongue = ellipse(0.0, y + h * 0.95, w * 0.62, h * 0.38);
        fill(pm, &tongue, rig.head, Rgb(255, 128, 146), 1.0);
        stroke(pm, &m, rig.head, pal.outline, 1.1, 1.0);
    } else {
        if a.mouth_style == MouthStyle::Cat {
            let w = 3.4 + smile.max(0.0) * 1.2;
            let d = 1.8 + smile.max(0.0) * 1.4;
            let p = path(&[Seg::M(-w, y - 0.6), Seg::Q(-w * 0.5, y + d, 0.0, y - 0.4), Seg::Q(w * 0.5, y + d, w, y - 0.6)]);
            stroke(pm, &p, rig.head, pal.outline.lighten(0.2), 1.1, 1.0);
            return;
        }
        let w = 3.8 + smile.max(0.0) * 1.6;
        let ey = y - smile * 0.9;
        let p = path(&[Seg::M(-w, ey), Seg::Q(0.0, y + smile * 3.4, w, ey)]);
        stroke(pm, &p, rig.head, pal.outline, 1.5, 1.0);
        if smile > 0.55 {
            // Tiny fang for the playful look.
            let fang = path(&[Seg::M(1.8, y + 1.0), Seg::L(3.2, y + 1.0), Seg::L(2.6, y + 2.8), Seg::Z]);
            fill(pm, &fang, rig.head, Rgb(255, 255, 255), 0.95);
        }
    }
}

fn path_center_line(p: &Path) -> Path {
    // Approximate the streak: from the clump's first to its last-but-one control area.
    let b = p.bounds();
    let mut pb = PathBuilder::new();
    let (cx, top, bot) = (b.left() + b.width() * 0.45, b.top() + 3.0, b.bottom() - 6.0);
    pb.move_to(cx, top);
    pb.quad_to(cx + b.width() * 0.2, (top + bot) * 0.5, cx + b.width() * 0.05, bot);
    pb.finish().unwrap_or_else(|| line(0.0, 0.0, 0.1, 0.1))
}

pub fn hair_front(pm: &mut Pixmap, a: &Appearance, sh: &Shapes, f: &Frame, rig: &Rig) {
    let pal = &a.palette;
    let sm = a.style.secondary_motion;
    // Bangs sway slightly about the hairline.
    let ts = rot_about(rig.head, f.secondary.bangs * 0.25 * sm, 0.0, -26.0);
    if !sh.bangs.is_empty() {
        let line_col = pal.hair.darken(0.5);
        if let Some(cv) = &sh.hair_cover {
            fill_vgrad(pm, cv, ts, pal.hair.lighten(0.06), pal.hair.darken(0.2), -33.0, 0.0);
        }
        for (path, side) in &sh.lock_clumps {
            let sw = if *side < 0.0 { f.secondary.hair_l } else { f.secondary.hair_r };
            let lt = rot_about(rig.head, (sw * 0.45 + f.secondary.hair_back * 0.15) * sm, side * 26.0, -6.0);
            fill_vgrad(pm, path, lt, pal.hair.lighten(0.08), pal.hair.darken(0.22), -6.0, 48.0);
            stroke(pm, path, lt, line_col, 0.55, 0.9);
            // A glossy streak down each lock.
            let c = path_center_line(path);
            stroke(pm, &c, lt, pal.hair.lighten(0.45), 0.9, 0.28);
        }
        for path in &sh.bangs {
            fill_vgrad(pm, path, ts, pal.hair.lighten(0.1), pal.hair.darken(0.28), -31.0, 0.0);
            stroke(pm, path, ts, line_col, 0.5, 0.85);
        }
        // Shine band following the crown, plus a soft wide glow under it.
        stroke(pm, &sh.hair_sheen, ts, pal.hair.lighten(0.5), 3.0, 0.07);
        stroke(pm, &sh.hair_sheen, ts, pal.hair.lighten(0.7), 1.1, 0.4);
        return;
    }
    if let Some(locks) = &sh.side_locks {
        let lt = rot_about(rig.head, f.secondary.hair_back * 0.25 * sm, 0.0, -10.0);
        fill_vgrad(pm, locks, lt, pal.hair, pal.hair.darken(0.3), -5.0, 52.0);
        stroke(pm, locks, lt, pal.outline, rig.ow, 1.0);
    }
    fill_vgrad(pm, &sh.hair_front, ts, pal.hair.lighten(0.04), pal.hair.darken(0.3), -30.0, 12.0);
    stroke(pm, &sh.hair_front, ts, pal.outline, rig.ow, 1.0);
    if let Some(st) = &sh.strands_front {
        stroke(pm, st, ts, pal.hair.lighten(0.3), 0.6, 0.35);
    }
    // Light band across the crown ("angel ring").
    stroke(pm, &sh.hair_sheen, ts, pal.hair.lighten(0.65), if sh.strands_front.is_some() { 1.8 } else { 2.6 }, 0.55 * a.style.highlight + 0.1);
}

pub fn accessories(pm: &mut Pixmap, a: &Appearance, sh: &Shapes, f: &Frame, rig: &Rig) {
    let sm = a.style.secondary_motion;
    let ow = rig.ow;
    for acc in a.accessories.iter().filter(|x| !matches!(x.attach, Attach::Neck | Attach::Waist | Attach::Legs)) {
        let (ax, ay) = match acc.attach {
            Attach::HeadTop => (0.0, -29.0),
            Attach::HeadLeft => (-24.0, -17.0),
            Attach::HeadRight => (24.0, -17.0),
            _ => (0.0, 0.0),
        };
        let side = if ax < 0.0 { -1.0 } else { 1.0 };
        let pos = (ax + acc.offset[0] * 29.0, ay + acc.offset[1] * 29.0);
        let base = rig.head.pre_translate(pos.0, pos.1).pre_scale(acc.scale, acc.scale);
        match acc.kind {
            AccessoryKind::Ribbon | AccessoryKind::Bow => {
                let k = if acc.kind == AccessoryKind::Bow { 1.35 } else { 1.0 };
                let tilt = side * 0.25 + f.secondary.ribbon * sm * 0.5;
                let ts = base.pre_scale(k, k).pre_rotate_at(tilt.to_degrees(), 0.0, 0.0);
                for tail_dir in [-1.0f32, 1.0] {
                    let t = ts.pre_rotate_at(tail_dir * 0.35f32.to_degrees() + f.secondary.ribbon * sm * 8.0, 0.0, 0.0);
                    shape(pm, &sh.bow_tail, t, acc.color.darken(0.08), a.palette.outline, ow * 0.9);
                }
                for s in [-1.0f32, 1.0] {
                    shape(pm, &sh.bow_loop, ts.pre_scale(s, 1.0), acc.color, a.palette.outline, ow);
                }
                let knot = ellipse(0.0, 0.0, 2.3, 2.3);
                shape(pm, &knot, ts, acc.color.lighten(0.15), a.palette.outline, ow * 0.8);
            }
            AccessoryKind::Hairclip => {
                for ang in [0.55f32, -0.55] {
                    let ts = base.pre_rotate_at(ang.to_degrees() + side * 20.0, 0.0, 0.0);
                    shape(pm, &sh.clip_bar, ts, acc.color, a.palette.outline, ow * 0.9);
                }
            }
            AccessoryKind::CatEars => {
                for s in [-1.0f32, 1.0] {
                    let ts = rig.head.pre_translate(s * 16.0 * acc.scale + acc.offset[0] * 29.0, -26.0 + acc.offset[1] * 29.0).pre_scale(s * acc.scale, acc.scale).pre_rotate_at((-0.12f32).to_degrees(), 0.0, 0.0);
                    shape(pm, &sh.cat_ear, ts, acc.color, a.palette.outline, ow);
                    fill(pm, &sh.cat_ear_inner, ts, a.palette.blush, 0.9);
                }
            }
            AccessoryKind::Ahoge => {
                let ts = base.pre_translate(0.0, 4.0).pre_rotate_at((f.secondary.ahoge * sm * 0.9).to_degrees(), 0.0, 0.0);
                stroke(pm, &sh.ahoge, ts, a.palette.outline, 4.6, 1.0);
                stroke(pm, &sh.ahoge, ts, acc.color, 2.8, 1.0);
            }
            AccessoryKind::CatClip => {
                let tilt = (-0.2f32 + f.secondary.ribbon * sm * 0.3).to_degrees();
                let ts = base.pre_rotate_at(tilt, 0.0, 0.0);
                for s in [-1.0f32, 1.0] {
                    let ear = path(&[Seg::M(s * 0.8, -2.2), Seg::L(s * 3.6, -5.6), Seg::L(s * 4.4, -1.2), Seg::Z]);
                    shape(pm, &ear, ts, acc.color, a.palette.outline, ow * 0.7);
                }
                let body = ellipse(0.0, 0.0, 4.9, 3.9);
                shape(pm, &body, ts, acc.color, a.palette.outline, ow * 0.7);
                for s in [-1.0f32, 1.0] {
                    fill(pm, &ellipse(s * 1.9, -0.3, 0.45, 0.55), ts, a.palette.outline, 1.0);
                    fill(pm, &ellipse(s * 3.0, 1.1, 0.9, 0.55), ts, a.palette.blush, 0.8);
                    let w = line(s * 4.0, 0.6, s * 6.4, 0.2);
                    stroke(pm, &w, ts, a.palette.outline, 0.3, 0.7);
                }
                fill(pm, &ellipse(0.0, 0.9, 0.5, 0.35), ts, a.palette.blush.darken(0.15), 1.0);
            }
            AccessoryKind::Scarf | AccessoryKind::NeckRibbon | AccessoryKind::SockBows => {}
        }
    }
}
