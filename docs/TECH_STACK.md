# Technology stack

**Decision: Rust + winit + softbuffer (Windows: layered window) + tiny-skia (CPU vector rasterizer) + x11rb / windows-sys adapters.**
See [DECISIONS/0001](DECISIONS/0001-technology-stack.md) for the reasoning.

| Concern | Choice |
|---|---|
| Language | Rust (stable), single static binary, no GC |
| Window / input | `winit` 0.30 (X11, Wayland, Windows, macOS) |
| Presenting pixels | `softbuffer` (X11/Wayland/macOS); `UpdateLayeredWindow` on Windows for true per-pixel alpha |
| Rendering | `tiny-skia`: anti-aliased paths, gradients, strokes, on the CPU |
| Text | `fontdue` + embedded DejaVu Sans |
| X11 integration | `x11rb` (pure Rust) |
| Windows integration | `windows-sys` |
| Scripting | `rhai` (sandboxable, no I/O by default) |
| Config / data | TOML (settings), JSON (characters, memory, reminders) |

## Candidates compared

| | Rust + winit + tiny-skia (chosen) | C++ / Qt 6 | Electron / web stack |
|---|---|---|---|
| Idle RAM | ~29 MB measured | ~60-100 MB typical with QtQuick | 150 MB+ |
| Transparent frameless | Verified on X11 (spike + app); Windows via layered window | Mature | Works, heavy |
| Click-through | `set_cursor_hittest`, per-pixel decision in app | Mature | Per-window only |
| Wayland positioning | Not possible (protocol), XWayland fallback | Same protocol limits | Same |
| Packaging | One binary; no runtime | Qt deployment + LGPL obligations | Chromium bundle |
| Build in this environment | Works offline-capable via crates.io | Qt not installed here, not spike-able | N/A |
| Risk | Smaller ecosystem for GUI settings | Larger binary, licensing | Violates "lightweight" |

Native platform APIs alone (Win32 + Xlib + Cocoa) were rejected as a *primary* approach because it triples
the window-management code; they are used only inside adapters where winit has no API.

## Spike results (Milestone 0)

A throwaway program created a transparent, borderless, always-on-top, click-through window on X11 (Xvfb) and
rasterized a 256x256 vector frame with tiny-skia: 0.11 ms/frame, `set_cursor_hittest(false)` accepted.
The real app then confirmed: window positioning, drag and release via synthetic XTEST input, right-click menu,
window enumeration with a real X server (tests). **Not verified:** compositing transparency visually (Xvfb has no
compositor), any Windows behavior, Wayland.

## Limitations of the stack

- CPU rendering costs ~1.3 ms per full frame (see [PERFORMANCE](PERFORMANCE.md)); fine for one or a few characters,
  GPU rendering would be needed for dozens.
- winit cannot hide windows from the taskbar on every platform; X11 uses the Utility window type, Windows uses skip-taskbar.
- No system tray in the current build (tray crates pull GTK on Linux).
