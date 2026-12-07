# AGENTS.md: instructions for AI coding sessions

- Rust workspace, `crates/*`. Dependencies point downward (see docs/ARCHITECTURE.md); do not add cycles or globals.
- Before finishing any change: `cargo clippy --workspace --all-targets` (warning-free) and `cargo test --workspace`
  (use `xvfb-run -a` if there is no `$DISPLAY`).
- Platform code lives only in `mochi-desktop` adapters and `mochi-app::present`. Behavior/physics/animation must stay platform-free.
- Adapters must report honest `Capabilities`; never return success for something unsupported.
- Privacy is architectural: every new data source needs its own opt-in flag in `Config::privacy`, off by default; never read titles,
  keystrokes, clipboard or screen content. No networking code.
- Appearance is data (`mochi-character`); do not hardcode looks in `mochi-render`. New body parts: `PartId` + `parts.rs` + layer order default.
- Animation changes need tests for seams / rest poses (see `clips.rs` tests). Look at the output: `MOCHI_RENDER_OUT=/tmp/x cargo test -p mochi-render`.
- Performance: do not add per-frame allocation or timers while idle; measure with `mochi --bench 30` and update docs/PERFORMANCE.md.
- Never claim Windows/macOS/Wayland behavior works unless it was run there; update the tables in docs/PLATFORM_COMPATIBILITY.md honestly.
- Test X11 end to end with Xvfb + python-xlib XTEST (see docs/TESTING.md); Xvfb has no compositor, so transparency shows as black.
- Keep docs in sync when capabilities or decisions change (add an ADR in docs/DECISIONS/).
