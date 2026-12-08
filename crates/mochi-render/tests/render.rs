use mochi_anim::{AnimController, BaseState, Expression, Gesture};
use mochi_character::{generate::generate, presets::presets, PartId};
use mochi_render::{hit_test, Renderer, View};
use tiny_skia::Pixmap;

fn view(w: u32, h: u32) -> View {
    View { scale: h as f32 / 150.0, origin: [w as f32 / 2.0, h as f32 * 0.93] }
}

fn alpha_count(pm: &Pixmap) -> usize {
    pm.pixels().iter().filter(|p| p.alpha() > 0).count()
}

fn advance(c: &mut AnimController, secs: f32) -> mochi_anim::Frame {
    let mut f = c.update(0.0);
    for _ in 0..(secs * 60.0) as usize {
        f = c.update(1.0 / 60.0);
    }
    f
}

#[test]
fn every_preset_renders_a_non_empty_centered_figure() {
    let mut r = Renderer::new();
    for def in presets() {
        let mut pm = Pixmap::new(400, 340).unwrap();
        let mut c = AnimController::new(1);
        let f = advance(&mut c, 0.3);
        r.render(&mut pm, &def.appearance, &f, view(400, 340));
        assert!(alpha_count(&pm) > 8000, "{} drew too little", def.name);
        assert!(hit_test(&pm, 200, 150, 128), "{}: centre of head must hit", def.name);
        assert!(!hit_test(&pm, 3, 3, 1), "{}: corner must be transparent", def.name);
    }
}

#[test]
fn every_base_state_and_gesture_renders_inside_the_canvas() {
    let mut r = Renderer::new();
    let def = presets().remove(0);
    for state in BaseState::ALL {
        let mut c = AnimController::new(2);
        c.force(state);
        let f = advance(&mut c, 0.6);
        let mut pm = Pixmap::new(400, 340).unwrap();
        r.render(&mut pm, &def.appearance, &f, view(400, 340));
        assert!(alpha_count(&pm) > 5000, "{state:?}");
        // Nothing should be clipped at the left/right edges for a character that stands in the middle.
        for y in 0..340 {
            assert!(!hit_test(&pm, 0, y, 1) && !hit_test(&pm, 399, y, 1), "{state:?} touches side edge at y={y}");
        }
    }
    for g in [Gesture::Wave, Gesture::Stretch, Gesture::Yawn, Gesture::Celebrate, Gesture::Shy] {
        let mut c = AnimController::new(2);
        c.play_gesture(g).unwrap();
        let f = advance(&mut c, g.duration() * 0.5);
        let mut pm = Pixmap::new(400, 340).unwrap();
        r.render(&mut pm, &def.appearance, &f, view(400, 340));
        assert!(alpha_count(&pm) > 5000, "{g:?}");
    }
}

#[test]
fn removing_a_layer_changes_the_output() {
    let mut r = Renderer::new();
    let def = mochi_character::presets::from_skin("v", "v", "mochi", Default::default());
    let mut c = AnimController::new(1);
    let f = advance(&mut c, 0.2);
    let mut full = Pixmap::new(400, 340).unwrap();
    r.render(&mut full, &def.appearance, &f, view(400, 340));
    let mut a2 = def.appearance.clone();
    a2.layer_order.retain(|p| *p != PartId::HairFront);
    let mut cut = Pixmap::new(400, 340).unwrap();
    r.render(&mut cut, &a2, &f, view(400, 340));
    assert_ne!(full.data(), cut.data());
}

#[test]
fn rendering_is_deterministic() {
    let mut r = Renderer::new();
    let def = generate(99);
    let mut c = AnimController::new(1);
    let f = advance(&mut c, 0.4);
    let (mut a, mut b) = (Pixmap::new(200, 240).unwrap(), Pixmap::new(200, 240).unwrap());
    r.render(&mut a, &def.appearance, &f, view(200, 240));
    r.render(&mut b, &def.appearance, &f, view(200, 240));
    assert_eq!(a.data(), b.data());
}

/// Writes contact sheets for visual inspection when `MOCHI_RENDER_OUT` is set.
#[test]
fn write_contact_sheets_for_manual_review() {
    let Ok(dir) = std::env::var("MOCHI_RENDER_OUT") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut r = Renderer::new();
    let (w, h) = (400u32, 340u32);

    let mut sheet = Pixmap::new(w * 4, h).unwrap();
    for (i, def) in presets().iter().enumerate() {
        let mut c = AnimController::new(1);
        c.set_expression(Expression::Happy);
        let f = advance(&mut c, 0.8);
        let mut pm = Pixmap::new(w, h).unwrap();
        r.render(&mut pm, &def.appearance, &f, view(w, h));
        sheet.draw_pixmap(i as i32 * w as i32, 0, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png(format!("{dir}/presets.png")).unwrap();

    let def = presets().remove(0);
    let states = [BaseState::Idle, BaseState::Walk, BaseState::Run, BaseState::JumpUp, BaseState::Fall, BaseState::Sit, BaseState::Sleep, BaseState::Climb, BaseState::Hang, BaseState::Play, BaseState::Drag, BaseState::Land];
    let mut sheet = Pixmap::new(w * 6, h * 2).unwrap();
    for (i, s) in states.iter().enumerate() {
        let mut c = AnimController::new(1);
        c.force(*s);
        let f = advance(&mut c, 0.25);
        let mut pm = Pixmap::new(w, h).unwrap();
        r.render(&mut pm, &def.appearance, &f, view(w, h));
        sheet.draw_pixmap((i % 6) as i32 * w as i32, (i / 6) as i32 * h as i32, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png(format!("{dir}/states.png")).unwrap();

    let exprs = [Expression::Neutral, Expression::Happy, Expression::Excited, Expression::Sad, Expression::Surprised, Expression::Sleepy, Expression::Shy, Expression::Annoyed];
    let mut sheet = Pixmap::new(w * 4, h * 2).unwrap();
    for (i, e) in exprs.iter().enumerate() {
        let mut c = AnimController::new(1);
        c.set_expression(*e);
        let f = advance(&mut c, 1.0);
        let mut pm = Pixmap::new(w, h).unwrap();
        r.render(&mut pm, &def.appearance, &f, view(w, h));
        sheet.draw_pixmap((i % 4) as i32 * w as i32, (i / 4) as i32 * h as i32, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png(format!("{dir}/expressions.png")).unwrap();
}

#[test]
fn sprite_head_tilt_and_blink_change_pixels_without_leaving_the_canvas() {
    let def = mochi_character::presets::from_skin("s", "s", "mochi-illustration", Default::default());
    assert!(def.appearance.sprite.is_some());
    let mut r = Renderer::new();
    let mut c = AnimController::new(3);
    let mut f = advance(&mut c, 0.3);
    let draw = |r: &mut Renderer, f: &mochi_anim::Frame| {
        let mut pm = Pixmap::new(400, 340).unwrap();
        r.render(&mut pm, &def.appearance, f, view(400, 340));
        pm
    };
    let open = draw(&mut r, &f);
    f.pose.eye_open_l = 0.0;
    f.pose.eye_open_r = 0.0;
    let blink = draw(&mut r, &f);
    assert_ne!(open.data(), blink.data(), "blink must be visible");
    f.pose.eye_open_l = 1.0;
    f.pose.eye_open_r = 1.0;
    f.pose.head_tilt = 0.15;
    let tilted = draw(&mut r, &f);
    assert_ne!(open.data(), tilted.data(), "head tilt must move the head");
    assert!(alpha_count(&tilted) > 5000);
}
