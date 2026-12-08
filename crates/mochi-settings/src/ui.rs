use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use mochi_anim::{AnimController, BaseState, Expression};
use mochi_character::{
    generate::generate, presets::from_skin, skin::builtin_skins, Accessory, AccessoryKind, Attach, CharacterDef, EyeStyle, HairStyle, MouthStyle, Outfit, PartId, Rgb,
    ShoeStyle,
};
use mochi_character::store::CharacterStore;
use mochi_core::{
    config::{Backend, Config, DisplayMode, MAX_ACTIVE_CHARACTERS},
    paths::AppPaths,
};
use mochi_render::{Renderer, View};
use std::time::Instant;
use tiny_skia::Pixmap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    General,
    Characters,
    Customize,
    Animation,
    Behavior,
    Desktop,
    Productivity,
    Plugins,
    Privacy,
    Performance,
}

const TABS: [(Tab, &str); 10] = [
    (Tab::General, "General"),
    (Tab::Characters, "Characters"),
    (Tab::Customize, "Customization"),
    (Tab::Animation, "Animation"),
    (Tab::Behavior, "Behavior"),
    (Tab::Desktop, "Desktop & monitors"),
    (Tab::Productivity, "Productivity"),
    (Tab::Plugins, "Plugins"),
    (Tab::Privacy, "Privacy"),
    (Tab::Performance, "Performance"),
];

pub struct SettingsApp {
    paths: AppPaths,
    config: Config,
    store: CharacterStore,
    chars: Vec<CharacterDef>,
    sel: usize,
    tab: Tab,
    tex: Option<TextureHandle>,
    anim: AnimController,
    renderer: Renderer,
    last: Instant,
    state: BaseState,
    expr: Expression,
    status: String,
    caps: Vec<String>,
    monitors: Vec<String>,
    plugins: Vec<String>,
    dirty_cfg: bool,
    dirty_char: bool,
}

/// Combo box over a fixed list of options; returns true when changed.
fn combo<T: Copy + PartialEq>(ui: &mut egui::Ui, label: &str, val: &mut T, opts: &[(T, &str)]) -> bool {
    let cur = opts.iter().find(|(v, _)| v == val).map(|(_, n)| *n).unwrap_or("?");
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(label).selected_text(cur).show_ui(ui, |ui| {
            for (v, n) in opts {
                if ui.selectable_label(v == val, *n).clicked() && v != val {
                    *val = *v;
                    changed = true;
                }
            }
        });
    });
    changed
}

fn color(ui: &mut egui::Ui, label: &str, c: &mut Rgb) -> bool {
    let mut a = [c.0, c.1, c.2];
    let mut ch = false;
    ui.horizontal(|ui| {
        ch = ui.color_edit_button_srgb(&mut a).changed();
        ui.label(label);
    });
    if ch {
        *c = Rgb(a[0], a[1], a[2]);
    }
    ch
}

fn slider(ui: &mut egui::Ui, label: &str, v: &mut f32, lo: f32, hi: f32) -> bool {
    ui.add(egui::Slider::new(v, lo..=hi).text(label)).changed()
}

fn part_name(p: PartId) -> &'static str {
    match p {
        PartId::HairBack => "Hair (back)",
        PartId::Legs => "Legs",
        PartId::Feet => "Shoes",
        PartId::Torso => "Torso",
        PartId::Clothing => "Clothing",
        PartId::Arms => "Arms",
        PartId::Head => "Head",
        PartId::Face => "Face",
        PartId::Eyes => "Eyes",
        PartId::Eyebrows => "Eyebrows",
        PartId::Mouth => "Mouth",
        PartId::HairFront => "Hair (front)",
        PartId::Accessories => "Accessories",
        PartId::Hands => "Hands",
    }
}

impl SettingsApp {
    pub fn new() -> Self {
        let paths = AppPaths::discover();
        let config = Config::load_or_default(&paths.config_file());
        let store = CharacterStore::new(paths.characters_dir());
        let chars = store.ensure_default().unwrap_or_default();
        let env = mochi_desktop::detect_environment();
        let mut adapter = mochi_desktop::create_adapter(env);
        let caps = adapter.capabilities().describe();
        let monitors = match adapter.monitors() {
            Ok(m) => m.iter().map(|m| format!("{m:?}")).collect(),
            Err(e) => vec![format!("not available: {e}")],
        };
        let plugins = discover_plugins(&paths);
        let sel = config.general.active_characters.first().and_then(|id| chars.iter().position(|c| &c.id == id)).unwrap_or(0);
        Self {
            paths,
            config,
            store,
            chars,
            sel,
            tab: Tab::General,
            tex: None,
            anim: AnimController::new(7),
            renderer: Renderer::new(),
            last: Instant::now(),
            state: BaseState::Idle,
            expr: Expression::Neutral,
            status: String::new(),
            caps,
            monitors,
            plugins,
            dirty_cfg: false,
            dirty_char: false,
        }
    }

    fn save_config(&mut self) {
        self.config.sanitize();
        self.status = match self.config.save(&self.paths.config_file()) {
            Ok(()) => {
                self.dirty_cfg = false;
                "Settings saved. The running companion reloads them within a few seconds.".into()
            }
            Err(e) => format!("Could not save settings: {e}"),
        };
    }

    fn save_char(&mut self) {
        if let Some(c) = self.chars.get(self.sel) {
            self.status = match self.store.save(c) {
                Ok(()) => {
                    self.dirty_char = false;
                    format!("Saved character \"{}\".", c.name)
                }
                Err(e) => format!("Could not save character: {e}"),
            };
        }
    }

    fn reload_chars(&mut self) {
        self.chars = self.store.ensure_default().unwrap_or_default();
        self.sel = self.sel.min(self.chars.len().saturating_sub(1));
    }

    fn draw_preview(&mut self, ui: &mut egui::Ui) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.anim.update(0.0);
        let frame = self.anim.update(dt);
        let (w, h) = (300u32, 330u32);
        if let (Some(c), Some(mut pm)) = (self.chars.get(self.sel), Pixmap::new(w, h)) {
            self.renderer.render(&mut pm, &c.appearance, &frame, View { scale: h as f32 / 150.0, origin: [w as f32 / 2.0, h as f32 * 0.93] });
            let img = ColorImage::from_rgba_premultiplied([w as usize, h as usize], pm.data());
            match &mut self.tex {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => self.tex = Some(ui.ctx().load_texture("preview", img, TextureOptions::LINEAR)),
            }
        }
        if let Some(t) = &self.tex {
            egui::Frame::new().fill(Color32::from_rgb(245, 242, 250)).corner_radius(8.0).show(ui, |ui| {
                ui.image((t.id(), egui::vec2(w as f32, h as f32)));
            });
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }

    fn tab_general(&mut self, ui: &mut egui::Ui) {
        let g = &mut self.config.general;
        let mut ch = false;
        ch |= slider(ui, "Character height (px)", &mut g.character_height, 60.0, 400.0);
        ch |= slider(ui, "Activity level", &mut g.activity_level, 0.0, 1.0);
        ch |= ui.checkbox(&mut g.use_24h_clock, "24-hour clock").changed();
        ui.separator();
        ui.label(format!("Active companions (max {MAX_ACTIVE_CHARACTERS}):"));
        for c in &self.chars {
            let mut on = g.active_characters.contains(&c.id);
            if ui.checkbox(&mut on, format!("{}  ({})", c.name, c.id)).changed() {
                if on && g.active_characters.len() < MAX_ACTIVE_CHARACTERS {
                    g.active_characters.push(c.id.clone());
                } else if !on {
                    g.active_characters.retain(|x| x != &c.id);
                }
                ch = true;
            }
        }
        self.dirty_cfg |= ch;
    }

    fn tab_characters(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("New from skin").clicked() {
                let n = self.chars.len() + 1;
                let id = format!("char-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(n as u64));
                let c = from_skin(&id, &format!("Companion {n}"), "mochi", Default::default());
                self.status = self.store.save(&c).map(|_| "Created.".to_string()).unwrap_or_else(|e| e.to_string());
                self.reload_chars();
            }
            if ui.button("Randomize new").clicked() {
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
                let c = generate(seed);
                self.status = self.store.save(&c).map(|_| "Generated a new character.".to_string()).unwrap_or_else(|e| e.to_string());
                self.reload_chars();
            }
            if ui.button("Duplicate").clicked() {
                if let Some(id) = self.chars.get(self.sel).map(|c| c.id.clone()) {
                    self.status = self.store.duplicate(&id).map(|_| "Duplicated.".to_string()).unwrap_or_else(|e| e.to_string());
                    self.reload_chars();
                }
            }
            if ui.button("Delete").clicked() && self.chars.len() > 1 {
                if let Some(id) = self.chars.get(self.sel).map(|c| c.id.clone()) {
                    self.status = self.store.delete(&id).map(|_| "Deleted.".to_string()).unwrap_or_else(|e| e.to_string());
                    self.config.general.active_characters.retain(|x| x != &id);
                    self.dirty_cfg = true;
                    self.reload_chars();
                }
            }
        });
        ui.separator();
        for i in 0..self.chars.len() {
            let label = format!("{}  ({})", self.chars[i].name, self.chars[i].id);
            if ui.selectable_label(i == self.sel, label).clicked() {
                self.sel = i;
            }
        }
        if let Some(c) = self.chars.get_mut(self.sel) {
            ui.separator();
            let mut ch = ui.text_edit_singleline(&mut c.name).changed();
            ui.label("Skin presets (replace colors, style and accessories):");
            ui.horizontal_wrapped(|ui| {
                for s in builtin_skins() {
                    if ui.button(&s.name).clicked() {
                        s.apply(&mut c.appearance);
                        c.skin = s.id.clone();
                        ch = true;
                    }
                }
            });
            self.dirty_char |= ch;
        }
    }

    fn tab_customize(&mut self, ui: &mut egui::Ui) {
        let Some(c) = self.chars.get_mut(self.sel) else { return };
        let a = &mut c.appearance;
        let mut ch = false;
        if a.sprite.is_some() {
            ui.label("This character uses the illustrated Mochi artwork (head, hair and skirt animate; arms and legs do not). The controls below only affect the vector look.");
            if ui.button("Switch to the editable vector look").clicked() {
                a.sprite = None;
                ch = true;
            }
        }
        ui.collapsing("Style", |ui| {
            ch |= combo(ui, "Hair", &mut a.hair_style, &[(HairStyle::LongBlunt, "Long, blunt fringe"), (HairStyle::LongStraight, "Long straight"), (HairStyle::Twintails, "Twintails"), (HairStyle::Ponytail, "Ponytail"), (HairStyle::Bob, "Bob")]);
            ch |= combo(ui, "Eyes", &mut a.eye_style, &[(EyeStyle::Doe, "Doe (round, dark)"), (EyeStyle::Round, "Round"), (EyeStyle::Sparkle, "Sparkle"), (EyeStyle::Sleepy, "Sleepy")]);
            ch |= combo(ui, "Mouth", &mut a.mouth_style, &[(MouthStyle::Smile, "Smile"), (MouthStyle::Cat, "Cat \u{201c}w\u{201d}")]);
            ch |= combo(ui, "Outfit", &mut a.outfit, &[(Outfit::OversizedHoodie, "Oversized hoodie + skirt"), (Outfit::Hoodie, "Hoodie"), (Outfit::Sailor, "Sailor"), (Outfit::Dress, "Dress")]);
            ch |= combo(ui, "Shoes", &mut a.shoe_style, &[(ShoeStyle::Plain, "Plain"), (ShoeStyle::Sneaker, "Sneakers")]);
        });
        ui.collapsing("Colors", |ui| {
            let p = &mut a.palette;
            for (n, c) in [
                ("Skin", &mut p.skin),
                ("Hair", &mut p.hair),
                ("Eyes", &mut p.iris),
                ("Eye glow", &mut p.iris_accent),
                ("Outfit", &mut p.outfit),
                ("Outfit accent / skirt", &mut p.outfit_accent),
                ("Shoes", &mut p.shoes),
                ("Blush", &mut p.blush),
                ("Outline", &mut p.outline),
            ] {
                ch |= color(ui, n, c);
            }
        });
        ui.collapsing("Proportions & rendering", |ui| {
            ch |= slider(ui, "Head size", &mut a.proportions.head_scale, 0.8, 1.3);
            ch |= slider(ui, "Body size", &mut a.proportions.body_scale, 0.8, 1.2);
            ch |= slider(ui, "Eye size", &mut a.proportions.eye_scale, 0.7, 1.3);
            ch |= slider(ui, "Hair volume", &mut a.proportions.hair_volume, 0.8, 1.3);
            ch |= slider(ui, "Outline width", &mut a.style.outline_width, 0.0, 3.0);
            ch |= slider(ui, "Shading", &mut a.style.shading, 0.0, 0.6);
            ch |= slider(ui, "Highlights", &mut a.style.highlight, 0.0, 1.0);
            ch |= slider(ui, "Secondary motion", &mut a.style.secondary_motion, 0.0, 1.5);
        });
        ui.collapsing("Accessories", |ui| {
            let mut remove = None;
            for (i, acc) in a.accessories.iter_mut().enumerate() {
                ui.group(|ui| {
                    ch |= combo(ui, &format!("Kind #{i}"), &mut acc.kind, &[(AccessoryKind::CatClip, "Cat clip"), (AccessoryKind::NeckRibbon, "Neck ribbon"), (AccessoryKind::SockBows, "Sock bows"), (AccessoryKind::Ribbon, "Ribbon"), (AccessoryKind::Bow, "Bow"), (AccessoryKind::Hairclip, "Hairclip"), (AccessoryKind::CatEars, "Cat ears"), (AccessoryKind::Scarf, "Scarf"), (AccessoryKind::Ahoge, "Ahoge")]);
                    ch |= combo(ui, &format!("Attach #{i}"), &mut acc.attach, &[(Attach::HeadTop, "Head top"), (Attach::HeadLeft, "Head left"), (Attach::HeadRight, "Head right"), (Attach::Neck, "Neck"), (Attach::Waist, "Waist"), (Attach::Legs, "Legs")]);
                    ch |= color(ui, "Color", &mut acc.color);
                    ch |= slider(ui, "Scale", &mut acc.scale, 0.4, 2.0);
                    ch |= slider(ui, "Offset X", &mut acc.offset[0], -1.0, 1.0);
                    ch |= slider(ui, "Offset Y", &mut acc.offset[1], -1.0, 1.0);
                    if ui.button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                a.accessories.remove(i);
                ch = true;
            }
            if ui.button("Add accessory").clicked() {
                a.accessories.push(Accessory { kind: AccessoryKind::Ribbon, attach: Attach::HeadRight, color: Rgb(255, 150, 170), offset: [0.0, 0.0], scale: 1.0 });
                ch = true;
            }
        });
        ui.collapsing("Layer order (back to front)", |ui| {
            let order = a.layer_order.clone();
            for (i, p) in order.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(part_name(*p));
                    if ui.add_enabled(i > 0, egui::Button::new("\u{2191}")).clicked() {
                        a.move_layer(*p, i - 1);
                        ch = true;
                    }
                    if ui.add_enabled(i + 1 < order.len(), egui::Button::new("\u{2193}")).clicked() {
                        a.move_layer(*p, i + 1);
                        ch = true;
                    }
                });
            }
            if ui.button("Reset order").clicked() {
                a.layer_order = mochi_character::default_layer_order();
                ch = true;
            }
        });
        self.dirty_char |= ch;
    }

    fn tab_animation(&mut self, ui: &mut egui::Ui) {
        ui.label("Preview how the selected character moves. This does not change any setting.");
        ui.separator();
        ui.label("State");
        ui.horizontal_wrapped(|ui| {
            for s in BaseState::ALL {
                if ui.selectable_label(self.state == s, format!("{s:?}")).clicked() {
                    self.state = s;
                    self.anim.force(s);
                }
            }
        });
        ui.label("Expression");
        ui.horizontal_wrapped(|ui| {
            for e in [Expression::Neutral, Expression::Happy, Expression::Excited, Expression::Sad, Expression::Surprised, Expression::Sleepy, Expression::Shy, Expression::Annoyed] {
                if ui.selectable_label(self.expr == e, format!("{e:?}")).clicked() {
                    self.expr = e;
                    self.anim.set_expression(e);
                }
            }
        });
        ui.separator();
        let mut m = self.config.general.activity_level;
        ui.label("Movement intensity follows the \u{201c}Activity level\u{201d} slider in General and the character's secondary motion in Customization.");
        if slider(ui, "Preview motion scale", &mut m, 0.0, 1.0) {
            self.anim.set_motion_scale(m);
        }
    }

    fn tab_behavior(&mut self, ui: &mut egui::Ui) {
        let mut ch = false;
        if let Some(c) = self.chars.get_mut(self.sel) {
            ui.label(format!("Personality of {}:", c.name));
            let p = &mut c.personality;
            for (n, v) in [("Energetic", &mut p.energetic), ("Playful", &mut p.playful), ("Calm", &mut p.calm), ("Gentle", &mut p.gentle), ("Curious", &mut p.curious), ("Adaptive", &mut p.adaptive)] {
                ch |= slider(ui, n, v, 0.0, 1.0);
            }
        }
        self.dirty_char |= ch;
        ui.separator();
        let pr = &mut self.config.privacy;
        let mut cc = ui.checkbox(&mut pr.personality_adaptation, "Let personality adapt slowly to how you use it").changed();
        cc |= ui.checkbox(&mut pr.behavioral_history, "Remember simple usage counters (stored locally)").changed();
        let q = &mut self.config.quiet;
        cc |= ui.checkbox(&mut q.enabled, "Quiet hours (calm, no wandering)").changed();
        if q.enabled {
            cc |= slider(ui, "From hour", &mut q.start_hour, 0.0, 24.0);
            cc |= slider(ui, "To hour", &mut q.end_hour, 0.0, 24.0);
        }
        self.dirty_cfg |= cc;
    }

    fn tab_desktop(&mut self, ui: &mut egui::Ui) {
        let g = &mut self.config.general;
        let mut ch = combo(
            ui,
            "Display mode",
            &mut g.display_mode,
            &[(DisplayMode::AlwaysVisible, "Always visible"), (DisplayMode::TemporarilyHidden, "Temporarily hidden"), (DisplayMode::InteractiveOnly, "Interactive only"), (DisplayMode::ReducedInFullscreen, "Reduced in fullscreen"), (DisplayMode::FocusFriendly, "Focus friendly")],
        );
        ch |= combo(ui, "Linux backend", &mut g.backend, &[(Backend::Auto, "Auto (X11/XWayland first)"), (Backend::X11, "X11"), (Backend::Wayland, "Wayland")]);
        ch |= ui.checkbox(&mut g.always_on_top, "Always on top").changed();
        ch |= ui.checkbox(&mut g.click_through, "Click-through").changed();
        self.dirty_cfg |= ch;
        ui.separator();
        ui.heading("What works on this system");
        for l in &self.caps {
            ui.label(l);
        }
        ui.separator();
        ui.heading("Monitors");
        for m in &self.monitors {
            ui.monospace(m);
        }
        ui.label("The character walks along every monitor's bottom edge. Window-based platforms need the privacy options below.");
    }

    fn tab_productivity(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.config.productivity;
        let mut ch = slider(ui, "Pomodoro work (min)", &mut p.pomodoro_work_min, 5.0, 90.0);
        ch |= slider(ui, "Short break (min)", &mut p.pomodoro_short_min, 1.0, 30.0);
        ch |= slider(ui, "Long break (min)", &mut p.pomodoro_long_min, 5.0, 60.0);
        ch |= ui.checkbox(&mut p.break_reminder_enabled, "Break reminders").changed();
        ch |= slider(ui, "Reminder interval (min)", &mut p.break_interval_min, 10.0, 240.0);
        ch |= ui.checkbox(&mut self.config.privacy.notifications, "Show speech bubbles / notifications").changed();
        self.dirty_cfg |= ch;
    }

    fn tab_plugins(&mut self, ui: &mut egui::Ui) {
        let pr = &mut self.config.privacy;
        self.dirty_cfg |= ui.checkbox(&mut pr.plugins_enabled, "Enable plugins (off by default)").changed();
        ui.label(format!("Plugin folder: {}", self.paths.plugins_dir().display()));
        ui.separator();
        if self.plugins.is_empty() {
            ui.label("No plugins installed.");
        }
        for p in &self.plugins {
            ui.label(p);
        }
        ui.separator();
        ui.label("Permissions are granted per plugin from a terminal, so nothing is approved by accident:\n  mochi plugin list\n  mochi plugin allow <id> --yes\n  mochi plugin revoke <id>");
    }

    fn tab_privacy(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.config.privacy;
        let mut ch = ui.checkbox(&mut p.desktop_awareness, "Desktop awareness (master switch)").changed();
        ui.add_enabled_ui(p.desktop_awareness, |ui| {
            ch |= ui.checkbox(&mut p.window_metadata, "Know where other windows are (positions only)").changed();
            ui.add_enabled_ui(p.window_metadata, |ui| {
                ch |= ui.checkbox(&mut p.active_window, "Know which window is active (never its title or content)").changed();
            });
        });
        ch |= ui.checkbox(&mut p.behavioral_history, "Keep local usage counters").changed();
        ui.separator();
        ui.label("Mochi never reads window titles, keystrokes, the clipboard or the screen, and has no networking code.");
        if ui.button("Reset all settings to defaults").clicked() {
            self.config.reset();
            ch = true;
        }
        self.dirty_cfg |= ch;
    }

    fn tab_performance(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.config.performance;
        let mut ch = ui.checkbox(&mut p.adaptive, "Adaptive frame rate").changed();
        ch |= slider(ui, "Active fps", &mut p.active_fps, 15.0, 120.0);
        ch |= slider(ui, "Idle fps", &mut p.idle_fps, 1.0, 30.0);
        ch |= slider(ui, "Sleeping fps", &mut p.sleeping_fps, 0.5, 15.0);
        self.dirty_cfg |= ch;
        ui.label("Lower values save power. Redraws are skipped entirely when nothing visibly changes.");
    }
}

fn discover_plugins(paths: &AppPaths) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(paths.plugins_dir()) {
        for e in rd.flatten() {
            let Ok(text) = std::fs::read_to_string(e.path().join("manifest.toml")) else { continue };
            match mochi_plugin::manifest::Manifest::parse(&text) {
                Ok(m) => out.push(format!("{} v{} ({}) \u{2013} {}", m.name, m.version, m.id, m.description)),
                Err(err) => out.push(format!("invalid plugin in {}: {err}", e.path().display())),
            }
        }
    }
    out.sort();
    out
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let dirty = self.dirty_cfg || self.dirty_char;
                if ui.add_enabled(dirty, egui::Button::new("Save")).clicked() {
                    if self.dirty_cfg {
                        self.save_config();
                    }
                    if self.dirty_char {
                        self.save_char();
                    }
                }
                if ui.button("Reload from disk").clicked() {
                    self.config = Config::load_or_default(&self.paths.config_file());
                    self.reload_chars();
                    self.dirty_cfg = false;
                    self.dirty_char = false;
                    self.status = "Reloaded.".into();
                }
                ui.label(if dirty { "Unsaved changes" } else { "" });
                ui.label(&self.status);
            });
        });
        egui::SidePanel::left("tabs").resizable(false).show(ctx, |ui| {
            ui.heading("Mochi");
            for (t, n) in TABS {
                if ui.selectable_label(self.tab == t, n).clicked() {
                    self.tab = t;
                }
            }
        });
        let preview_tab = matches!(self.tab, Tab::Characters | Tab::Customize | Tab::Animation | Tab::Behavior);
        if preview_tab {
            egui::SidePanel::right("preview").resizable(false).show(ctx, |ui| {
                ui.heading("Live preview");
                self.draw_preview(ui);
            });
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                Tab::General => self.tab_general(ui),
                Tab::Characters => self.tab_characters(ui),
                Tab::Customize => self.tab_customize(ui),
                Tab::Animation => self.tab_animation(ui),
                Tab::Behavior => self.tab_behavior(ui),
                Tab::Desktop => self.tab_desktop(ui),
                Tab::Productivity => self.tab_productivity(ui),
                Tab::Plugins => self.tab_plugins(ui),
                Tab::Privacy => self.tab_privacy(ui),
                Tab::Performance => self.tab_performance(ui),
            });
        });
    }
}
