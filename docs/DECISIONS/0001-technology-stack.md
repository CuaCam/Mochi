# ADR 0001: Technology stack

Status: accepted. Date: 2026-12.

**Context.** The product needs transparent always-on-top windows, per-pixel input, low idle cost, and Linux+Windows first-class support.

**Decision.** Rust with winit, softbuffer/layered windows, tiny-skia.

**Why.** Lowest measured memory (29 MB), no runtime to ship, one codebase for all platforms, vector rendering fits the
code-first character requirement, tiny-skia needs no GPU (the reference machine has an integrated GPU and drivers vary).
Qt would also work but could not be spiked here and adds licensing/deploy weight; Electron breaks the resource goals.

**Consequences.** Settings UI needs a separate approach (see ADR 0004). GPU path is a future option behind the `Presenter` trait.
