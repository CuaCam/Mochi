# ADR 0002: Wayland strategy

Status: accepted.

Wayland deliberately forbids clients from positioning their own windows, reading other windows, or reading the global
pointer. Bypassing that is out of scope and against the security model.

**Decision.** On Wayland sessions with XWayland available, run through X11 (`backend = "auto"`), which restores window
positioning. On pure Wayland, report capabilities honestly (`mochi capabilities`), keep the companion stationary, and keep
animation, bubbles, menu and utilities working. Never report success for an unsupported action.
