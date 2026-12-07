# Testing

```bash
cargo test --workspace                    # unit + integration (about 126 tests)
xvfb-run -a cargo test --workspace        # CI style: gives the X11 adapter tests a real X server
cargo clippy --workspace --all-targets    # must be warning-free
```

Status vocabulary: **Automated** (a test asserts it), **Run** (executed by hand and observed), **Unverified**.

| Area | Evidence |
|---|---|
| Character model, store, skins, generation | Automated (path traversal, corrupt files, future versions, clamping, determinism) |
| Animation | Automated: transition reachability, loop seams, gesture rest poses, crossfade has no pops, priorities/compatibility, expressions, blink, spring stability |
| Rendering | Automated: every preset and every state/gesture draws inside the canvas, layer removal changes output, determinism; **Run**: contact sheets reviewed by eye |
| Behavior | Automated: quiet hours/focus restrict to calm actions, cooldowns, activity scaling, adaptation gradual/disable/reset, reproducibility |
| Movement physics, config, privacy, perf governor | Automated |
| Desktop adapters | Automated against a real X server (Xvfb); Windows adapter compiled in CI only |
| Utilities | Automated (injected time) |
| Plugins | Automated: sandbox limits, permission gating, native protocol abuse, consent bound to manifest hash |
| App end-to-end on X11 | **Run** under Xvfb: window shown, drag/throw via XTEST, right-click menu, `--bench`. Not automated |
| Windows / macOS / Wayland / real window managers | **Unverified** |

Regression tests exist for bugs found during development: gestures not returning to the rest pose, intermittent X connection resets, never-settling springs.
`MOCHI_RENDER_OUT=dir cargo test -p mochi-render` writes PNG contact sheets for visual review.
