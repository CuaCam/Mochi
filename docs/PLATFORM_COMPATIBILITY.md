# Platform compatibility

Legend: **V** = verified in this project (tests or a live run), **C** = compiles / unit-tested only, **N** = not implemented, **?** = unverified.

| Capability | Linux X11 | Linux Wayland + XWayland | Linux Wayland only | Windows 10/11 | macOS |
|---|---|---|---|---|---|
| Transparent borderless window | V (ARGB; compositor needed to see it) | V via X11 path | ? | C (layered window) | N |
| Always on top | V flag set (needs a WM to honor) | same | not available | C | N |
| Window positioning / drag / throw | V (XTEST drag) | same as X11 | **no** (protocol) | C | N |
| Click-through (per pixel) | V (`set_cursor_hittest`) | same | rect only | C (layered = native) | N |
| Global pointer | V | V via X11 | no | C | N |
| Monitors | V | V | winit fallback | C | N |
| Other-window geometry (opt-in) | V (tests with real X server) | V | no | C | N |
| Active window | needs EWMH WM (reported as unavailable otherwise) | same | no | C | N |
| DPI scaling | winit scale factor | same | same | C | N |

The app never pretends: `mochi capabilities` prints what the running desktop supports and why anything is unavailable.
Unsupported features degrade (e.g. no window awareness ⇒ the character uses only the screen floor and walls).

## Linux
Prefers X11/XWayland (`backend = "auto"`). Tested under Xvfb without a window manager, so enumeration falls back to root children.
Real-WM behavior (GNOME, KDE, Cinnamon on Linux Mint) is **unverified**.

## Windows
Uses `EnumWindows` (skipping cloaked/tool windows), DWM frame bounds, `GetForegroundWindow`, layered windows via `UpdateLayeredWindow`, `skip_taskbar`.
CI (GitHub Actions, `windows-latest`) builds, lints and passes the full test suite including the Windows adapter's unit tests (verified 2026-12-07); nobody has run the app on a real Windows desktop yet, so window behavior is unverified. Expect first-run issues; please report them.

## macOS strategy
Architecture is ready: add a `MacAdapter` (CoreGraphics `CGWindowListCopyWindowInfo` for geometry, which needs Screen Recording permission for
titles only and Accessibility for active-window; the app never needs titles) plus a `Presenter` using a transparent `NSWindow`
(winit already creates one; softbuffer presents ARGB). Menu-bar status item replaces the tray. Hit-testing and everything above the adapter are shared.
Not started because the spec makes Linux and Windows the first-class targets.
