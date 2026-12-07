//! Mochi settings window and character editor (ADR 0004).
//!
//! Edits `config.toml` and the character JSON files through the same crates the
//! app uses, so what you see in the live preview is exactly what the app draws.
//! The running app hot-reloads the config; characters are picked up on restart
//! of the companion (or when it is re-added from its menu).

mod ui;

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_title("Mochi settings").with_inner_size([980.0, 680.0]).with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("Mochi settings", opts, Box::new(|_cc| Ok(Box::new(ui::SettingsApp::new()))))
}
