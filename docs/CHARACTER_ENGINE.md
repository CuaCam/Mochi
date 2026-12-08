# Character engine

## Data model (`mochi-character`)
`CharacterDef` (JSON, versioned) = id, name, skin, `Appearance`, `PersonalityDef`.
`Appearance` = palette (9 colors), hair style (incl. long blunt fringe), eye style (incl. doe), mouth style, shoe style, outfit (incl. oversized hoodie + pleated skirt), accessories (incl. cat clip, neck ribbon, sock bows) (kind, attach point, color, offset, scale),
proportions (head/body/eye scale, hair volume), render style (outline width, shading, highlight, secondary-motion strength) and an explicit
back-to-front `layer_order` over 14 `PartId`s (hair back, legs, feet, torso, clothing, arms, head, face, eyes, eyebrows, mouth, hair front, accessories, hands).
Loading sanitizes ranges and removes duplicate layers; ids are restricted to `[A-Za-z0-9_-]` (no path traversal); files are written atomically.
Store operations: save, load, list (one corrupt file never hides the rest), duplicate, delete.

## Skins and presets
A `Skin` carries a full `Appearance`; applying a skin keeps the user's layer order. Four builtin skins, four presets (own personalities), and
`generate(seed)` for deterministic procedural characters. Third-party skins are JSON with `author` and `license` fields.

## Rendering (`mochi-render`)
Coordinates: character is 100 units tall; body space (origin at ground) and head space (origin at head center). Static geometry (head, hair, tails,
fringe, torso, skirt, bows, ears, scarf...) is built once per appearance fingerprint as Bézier paths; each frame only transforms them.
Eyes (sclera, gradient iris, glow, pupil, two highlights, sparkle, lash wing), brows, mouth (closed arc / open with tongue / fang), blush and nose are parametric from the pose.
No raster assets are used. `hit_test` provides pixel-accurate hit testing on the rendered frame.
An optional asset pipeline for external SVG is *not* implemented.

## Animation (`mochi-anim`)
- `Pose` = root offset/rotation, squash, lean, head tilt/nod, arm angles + reach, foot offsets, leg length, eyes, brows, mouth, blush, gaze.
- 13 base states (idle, walk, run, jump, fall, land, sit, lie down, sleep, climb, hang, play, drag) as procedural clips; legal-transition table and priorities; non-looping auto-next; crossfade keeps the outgoing clip running.
- 9 gestures (wave, stretch, yawn, look around, surprise, happy, shy, notify, celebrate) with channel masks, priorities and a compatibility table (no waving while falling).
- Expression layer (8 expressions) blended smoothly, blinking with occasional double blinks, look-at layer, facing turn animation.
- Secondary motion: damped springs for hair, tails, bangs, skirt, ribbon, ahoge, scarf, driven by body acceleration, with a dead-zone so idle breathing does not wake the CPU.
Adding a clip = add a `BaseState`/`Gesture` variant, its table entries and a `sample` arm; tests enforce loop seams, rest-pose start/end and transition reachability.

## Illustrated sprites

`Appearance::sprite` (optional) names a built-in illustrated sprite. The "Mochi (illustration)" skin is the character sheet artwork supplied by the project owner,
cut out (`tools/cutout.py`: de-fringed alpha, hair gaps kept transparent) and split into overlapping layers (`tools/layers.py`):
body, head, left/right side hair, skirt. The renderer moves the head about the neck (nod/tilt), sways the side hair and shears the skirt,
redraws eyelids for blinks/sleep, opens the mouth when talking and adds blush. A half-size pyramid keeps the artwork sharp when scaled down.
Arms and legs are not separate layers, so gestures that need them (waving, jumping limbs) are not visible; the fully animated vector look is the default `mochi` skin; the sprite is the `mochi-illustration` skin.
