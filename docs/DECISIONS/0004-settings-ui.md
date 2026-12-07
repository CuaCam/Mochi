# ADR 0004: Settings interface

Status: implemented (v1).

The companion process must stay tiny, so a settings UI must not live in it. The plan is a separate `mochi-settings` binary
(egui) that edits `config.toml` and character JSON through the same library crates; the running app already hot-reloads the config.
`mochi-settings` (crate `crates/mochi-settings`, eframe/egui with the glow backend) now exists: General, Characters, Customization (style, colors, proportions,
accessories, layer order, skins), Animation preview, Behavior, Desktop & monitors (honest capability list), Productivity, Plugins, Privacy, Performance.
It is launched from the character's context menu. Plugin permission grants intentionally stay in the CLI. Verified under Xvfb only.
