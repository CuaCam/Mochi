# Performance

Budgets (targets from the spec): idle CPU ~<1 %, idle RAM <100-150 MB, 30-60 FPS while active, no high-frequency work while idle.

## Measured (Linux x86-64 cloud VM, 2 vCPU, Xvfb, release build, `mochi --bench 40`)
**Not the reference machine** (Ryzen 5 PRO 3500U); treat as relative numbers and re-measure there.

| Scenario | CPU | RSS | Notes |
|---|---|---|---|
| 1 companion, calm (`--activity 0`) | **1.1 %** | 28.8 MB | ~6 frames/s drawn, includes initial drop-in |
| 1 companion, default activity | ~1.4 % (before the final tuning pass) | 28.7 MB | |
| 4 companions, lively, mostly active | 25 % | 30.6 MB | ~190 frames/s total (~48 ticks/s) |
| Startup to first frame | 30-50 ms | | |
| Render cost | 1.3-1.5 ms per full 285x307 frame; spread evenly over parts (no hotspot) | | `cargo run --release -p mochi-render --example bench` |
| Present (X11 XPutImage) | 0.08 ms | | |

X server and compositor cost are not included (not measurable under Xvfb). Windows numbers: **not measured**.

## How it stays cheap
- Adaptive governor: Active 60 fps / Idle 8 fps / Sleeping 4 fps / Background 1 Hz heartbeat / Interactive 60 fps (all configurable under `[performance]`).
- Frames are skipped when the pose changed less than an invisible threshold (coarser in resting states).
- Springs have a dead-zone so tiny drives do not keep animation "alive".
- Geometry cached per appearance; no allocation of paths per frame; single thread, no background threads.
- Window enumeration only when the user enabled it, every 0.5-4 s depending on state.
- Findings from profiling: the first idle build drew ~12 frames/s at 2 % CPU; the cause was sub-pixel breathing and never-settling springs, fixed by thresholds and the dead-zone (-45 %).

## Not yet done
Multi-character stress beyond 4, long-run memory soak test, Windows and reference-hardware measurement.
