# Architecture

Cargo workspace; dependencies only point downward, there are no cycles and no global mutable state.

```
mochi-app  (binary: winit windows, input, tick loop, wiring)
 ├─ mochi-core      config, privacy gates, perf governor, event bus, movement physics (World/Body)
 │    └─ mochi-desktop   adapter trait + X11 / Windows / Null adapters, capability model, window tracker
 ├─ mochi-behavior  personality, weighted selection, interaction memory, provider trait
 ├─ mochi-utils     clock, reminders, pomodoro, focus, break reminder, notification filter
 ├─ mochi-plugin    manifest, grants, rhai sandbox, native (process) host
 ├─ mochi-render    tiny-skia renderer (cached geometry + per-frame transforms)
 │    └─ mochi-anim      pose, clips, state machine, expression/gesture layers, springs
 └─ mochi-character data model, skins, presets, procedural generation, JSON store
```

| Spec area | Where |
|---|---|
| Application core (lifecycle, config, events, instances) | `mochi-app::app`, `mochi-core::{config,events,paths}` |
| Character engine | `mochi-character` |
| Rendering engine | `mochi-render` |
| Animation engine | `mochi-anim` |
| Behavior engine | `mochi-behavior`, executed by `mochi-app::runner` |
| Desktop integration | `mochi-desktop` (+ `mochi-core::world` for physics on normalized geometry) |
| Utilities | `mochi-utils` (time is passed in; no dependency on behavior) |
| Plugins | `mochi-plugin`, `mochi-app::plugins` |
| Settings / UI | config file + context menu (graphical editor: not yet, ADR 0004) |

## Data flow per tick

1. Governor interval elapsed → `tick()`.
2. Refresh world (monitors; other windows only if the user granted `window_metadata`), feed `WindowTracker` events to reactions.
3. Poll pointer (adapter, if supported). Tick utilities once per second; deliver notifications as bubble + gesture.
4. Per companion: apply drag, `Body::update` against the `World`, `Runner` advances the current task, animation synced to the physical mode,
   behavior engine picks the next action when idle, `AnimController::update` produces a `Frame`.
5. Render only if the frame differs from the last drawn one beyond a threshold; present; reposition window if the body moved.
6. Classify performance state (Active/Idle/Sleeping/Background/Interactive) and schedule the next wake-up.

## Key interfaces

- `DesktopAdapter` (`monitors`, `windows(access)`, `pointer`, `capabilities`) is the only platform seam; behavior and physics see normalized `Monitor`/`WindowInfo` only.
- `Presenter` abstracts getting a pixmap onto a transparent window.
- `BehaviorProvider` lets a future local-AI or plugin decision maker replace the weighted engine without touching the app loop.
- `Pose` is the contract between animation and rendering.

## Multi-character

Each companion is an `Instance` with its own window, `Body`, `AnimController`, `BehaviorEngine`, `Runner` and renderer cache.
Limit: 8. Rendering cost scales linearly and idle companions cost nothing because frames are only drawn when they change.
Companions do not yet interact with one another.

## Security boundaries

See [DECISIONS/0003](DECISIONS/0003-plugin-isolation.md) and PLUGIN_DEVELOPMENT.md. The app contains no networking code,
never reads keystrokes, clipboard, screenshots or window titles (titles are hard-wired off in `privacy::window_access`).
