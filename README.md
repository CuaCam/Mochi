# Mochi

![CI](https://github.com/CuaCam/mochi/actions/workflows/ci.yml/badge.svg)

A lightweight, cross-platform desktop companion: an animated anime-chibi character that lives on
your desktop, walks, sits, sleeps, reacts to you, and helps with small productivity tasks.
Everything is drawn **by code** (vector paths, no sprite sheets), runs locally, and collects nothing.

> Status: early release (v0.1). See [Known limitations](#known-limitations) and
> [docs/ROADMAP.md](docs/ROADMAP.md) for exactly what is and is not done.

## Features

- Procedural chibi renderer (tiny-skia) with data-driven appearance, skins, presets and seeded generation.
- Real animation system: state machine, crossfades, masked gesture layer, expressions, blinking, look-at, spring-based hair/ribbon/skirt motion.
- Walks, runs, jumps, climbs, hangs, sits, sleeps; lands on screen floors and (opt-in) window edges.
- Weighted, personality-driven behavior with slow adaptation; quiet hours and focus mode respected.
- Pomodoro, focus sessions, reminders, break suggestions, clock; all independent of the behavior engine.
- Multiple simultaneous characters.
- Sandboxed script plugins (rhai) and out-of-process native plugins, both permission-gated.
- Privacy first: every sensitive capability is opt-in; no network code at all.

## Install and run

Requires a Rust toolchain (stable, 1.80+).

```bash
git clone https://github.com/CuaCam/mochi && cd mochi
cargo run --release -p mochi-app            # runs the `mochi` binary
# or build once and copy target/release/mochi anywhere
```

No system libraries are needed on Linux (X11 and Wayland are loaded dynamically). Linux needs an X11 or
XWayland session for full movement (see [platform compatibility](docs/PLATFORM_COMPATIBILITY.md)).

### Using it

- **Drag** the character to pick it up; release to throw it. **Click** to pet. **Right-click** for the menu
  (time, nap, Pomodoro, focus session, click-through, hide, add/dismiss companion, quit).
- `mochi capabilities` shows what your desktop supports and why something is unavailable.
- `mochi remind 10 Stretch your legs` adds a reminder; `mochi paths` shows config/data locations.
- `mochi plugin list | allow <id> [--yes] | revoke <id>` manages plugins.
- Options: `--count N`, `--activity 0..1`, `--exit-after SEC`, `--bench SEC`, `--screenshot FILE`.

### Settings

Settings are a TOML file (`mochi paths` prints the location); the running app reloads it within a few seconds.
`mochi-settings` is a graphical settings window and character editor (right-click the character, "Settings...", or run `mochi-settings`).
It covers every section below plus a live character preview. You can also edit the file by hand. Example:

```toml
[general]
character_height = 150.0      # logical px
activity_level = 0.5          # 0 calm .. 1 lively
display_mode = "always_visible"  # temporarily_hidden | interactive_only | reduced_in_fullscreen | focus_friendly
click_through = false
backend = "auto"              # x11 | wayland

[privacy]                     # everything sensitive is OFF by default
desktop_awareness = false     # master switch for looking at other windows
window_metadata = false       # lets her stand on / climb windows
active_window = false
behavioral_history = false    # persist interaction counters
personality_adaptation = true
plugins_enabled = false

[quiet]
enabled = true
start_hour = 22.0
end_hour = 7.0
```

## Development

```bash
cargo test --workspace           # 124+ tests; X11 tests use $DISPLAY (xvfb-run -a cargo test ...)
cargo clippy --workspace --all-targets
MOCHI_RENDER_OUT=/tmp/out cargo test -p mochi-render   # writes contact sheets (PNG) for visual review
cargo run --release -p mochi-render --example bench    # per-part render cost
```

Docs: [Architecture](docs/ARCHITECTURE.md) · [Tech stack](docs/TECH_STACK.md) · [Character engine](docs/CHARACTER_ENGINE.md) ·
[Plugins](docs/PLUGIN_DEVELOPMENT.md) · [Testing](docs/TESTING.md) · [Performance](docs/PERFORMANCE.md) ·
[Platforms](docs/PLATFORM_COMPATIBILITY.md) · [Roadmap](docs/ROADMAP.md) · [Decisions](docs/DECISIONS/)

## Known limitations

- Windows and macOS were **not run** on a real desktop (development sandbox is Linux). The Windows build, clippy and the full test suite pass in CI,
  but live window behavior is unverified. macOS is not implemented.
- Native Wayland (no XWayland) cannot position windows: the character stays where the compositor puts it.
- The settings window was only run under Xvfb (Linux); it is not verified on Windows.
- No system tray; the context menu on the character is the control surface.
- Reminders fall inside quiet hours are suppressed by the notification filter (logged, not shown).
- Changing `character_height` or `active_characters` needs a restart.

## License

MIT. Bundled font: DejaVu Sans (free license, `assets/fonts/LICENSE-DejaVu.txt`).
