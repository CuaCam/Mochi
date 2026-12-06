
# PROJECT: VIRTUAL COMPANION
## Autonomous Development Master Specification

You are an autonomous senior software architect, cross-platform desktop engineer, 2D graphics engineer, animation engineer, performance engineer, and QA engineer.

Your task is to independently research, design, implement, test, debug, optimize, and document a production-quality cross-platform 2D Desktop Companion application.

Do not merely generate a prototype or a visual demonstration.

Build a real, functional, maintainable, extensible desktop application.

You have considerable freedom to choose the implementation details, but you must respect all product requirements, technical constraints, performance objectives, and acceptance criteria in this specification.

==================================================
1. PRODUCT VISION
==================================================

Build a lightweight desktop application featuring one or more interactive, animated, humanoid 2D anime chibi characters.

The primary character is a cute female anime chibi with a distinct personality.

The character should feel like a living companion rather than a static animated image.

It should be able to:
- Live directly on the user's desktop.
- Walk, run, jump, climb, sit, sleep, and perform spontaneous actions.
- Interact with the mouse cursor and user input.
- Interact with desktop windows and screen boundaries.
- React to desktop activity when the user explicitly permits it.
- Develop behavioral tendencies based on user interactions.
- Provide small productivity utilities.
- Support multiple characters and character customization.
- Support extensions through a secure plugin system.

The application must prioritize:
1. Stability.
2. Low resource consumption.
3. Natural character behavior.
4. High-quality animation.
5. Cross-platform compatibility.
6. Long-term extensibility.

Never sacrifice application stability or user productivity for unnecessary visual effects.

==================================================
2. TARGET PLATFORMS
==================================================

Primary platforms:
- Linux
- Windows

Future platform:
- macOS

Use a shared application core with platform-specific adapters.

Do not assume that desktop integration capabilities are identical across platforms.

Research and explicitly evaluate:
- Linux X11.
- Linux Wayland.
- Windows desktop window management.
- macOS window management and Accessibility permissions.

Detect the active environment at runtime.

Implement capability detection rather than assuming that an operating system supports every feature.

For unsupported features:
- Provide a graceful fallback.
- Clearly communicate limitations.
- Keep the rest of the application functional.
- Never falsely report a successful interaction.

Linux and Windows must be treated as first-class development targets.

macOS compatibility should be considered in the architecture without unnecessarily increasing the initial development scope.

==================================================
3. TECHNOLOGY SELECTION
==================================================

You must independently research and select the most appropriate technology stack.

Do not select a framework simply because it is familiar.

Evaluate relevant candidates, potentially including:
- C++ with Qt.
- Rust with an appropriate desktop GUI/rendering framework.
- Native platform APIs.
- Other lightweight cross-platform solutions.

Evaluate:
- CPU and RAM consumption.
- Transparent and borderless windows.
- Always-on-top behavior.
- Mouse input and click-through.
- Multi-monitor support.
- Window tracking.
- Custom 2D rendering.
- Animation performance.
- Linux X11 and Wayland support.
- Windows integration.
- macOS extensibility.
- Packaging and distribution.
- Long-term maintenance.

Avoid unnecessarily heavyweight technologies such as Electron unless you can demonstrate a compelling technical reason.

Python must not be chosen as the main runtime solely because it is easy to prototype.

Before committing to the stack:
1. Research current official documentation.
2. Compare at least three realistic approaches.
3. Identify technical limitations.
4. Build small technical spikes for high-risk functionality.
5. Benchmark the candidates when practical.
6. Document the decision and its reasoning.

Create:
- docs/TECH_STACK.md
- docs/ARCHITECTURE.md
- docs/DECISIONS/

Do not spend excessive time researching. Once sufficient evidence exists, make a decision and start implementing.

==================================================
4. CORE ARCHITECTURE
==================================================

Design a modular architecture with clearly defined responsibilities.

The following systems should be independently maintainable:

A. Application Core
- Application lifecycle.
- Configuration.
- Event dispatching.
- Service management.
- Character instance management.
- Resource management.

B. Character Engine
- Character model.
- Body part definitions.
- Character appearance.
- Layer management.
- Rigging.
- Skin management.
- Customization.

C. Rendering Engine
- Vector rendering.
- Procedural geometry.
- Bézier paths.
- Layer composition.
- Shader support where beneficial.
- Efficient rendering and caching.

D. Animation Engine
- Animation state machine.
- Skeleton and joints.
- Animation blending.
- Procedural motion.
- Physics-inspired secondary motion.
- Facial expressions.
- Transition management.

E. Behavior Engine
- Personality traits.
- Action selection.
- Context awareness.
- Scheduling.
- Interaction memory.
- Behavioral adaptation.

F. Desktop Integration
- Transparent windows.
- Always-on-top behavior.
- Mouse input.
- Window tracking.
- Screen boundary detection.
- Multi-monitor support.
- Platform-specific integration.

G. Utility System
- Clock.
- Reminders.
- Notifications.
- Pomodoro.
- Productivity assistance.

H. Plugin System
- Plugin discovery.
- Plugin lifecycle.
- Scripting runtime.
- Sandboxing.
- Native extension interfaces.
- Permission management.

I. Settings and UI
- Configuration.
- Character editor.
- Appearance editor.
- Behavior settings.
- Performance settings.
- Privacy settings.
- Plugin management.

Establish clear interfaces between modules.

Avoid circular dependencies and tightly coupled global state.

Use dependency injection or an equivalent mechanism where appropriate.

Do not create unnecessary abstractions or over-engineer simple functionality.

==================================================
5. CHARACTER CREATION AND RENDERING
==================================================

This is one of the most important parts of the project.

The primary character must be a female anime chibi.

Visual requirements:
- Large expressive anime eyes.
- Detailed hair.
- Distinct facial features.
- Small chibi body proportions.
- Attractive clothing.
- Accessories.
- Multiple facial expressions.
- Smooth and natural movement.

CODE-FIRST REQUIREMENT:

Prioritize generating character graphics through code.

Possible techniques:
- Vector paths.
- Bézier curves.
- Procedural geometry.
- Layered rendering.
- Parametric shapes.
- Skeleton-based deformation.
- Shader-based effects.

External assets are permitted when they substantially improve quality.

However:
- Do not make a static raster image the foundation of the character engine.
- Do not rely on pre-rendered sprite sheets as the primary animation architecture.
- Keep character components independently editable.
- Make appearance data-driven.

Design a character representation that separates:
- Head.
- Face.
- Eyes.
- Eyebrows.
- Mouth.
- Hair.
- Torso.
- Arms.
- Hands.
- Legs.
- Feet.
- Clothing.
- Accessories.

The actual decomposition may be adjusted based on the selected rendering technology.

Support layer ordering and animation-aware attachment points.

Build a skin system that allows different visual styles without rewriting the character engine.

A skin should be capable of defining:
- Colors.
- Materials.
- Visual styles.
- Hair variations.
- Eye variations.
- Clothing.
- Accessories.
- Rendering parameters.

Support procedural character generation where practical.

Provide a reasonable asset pipeline for optional external SVG or other suitable resources.

Respect asset licensing and document third-party assets.

==================================================
6. CHARACTER CUSTOMIZATION
==================================================

Support two customization levels.

A. Preset Customization
- Character presets.
- Hairstyles.
- Eye styles.
- Clothing.
- Colors.
- Accessories.
- Skins.

B. Advanced Character Editor
- Individual body-part customization.
- Layer ordering.
- Appearance parameters.
- Hair customization.
- Eye customization.
- Clothing customization.
- Accessory positioning.
- Skin selection.
- Character preview.

Customization data must be serializable.

Users must be able to save, load, duplicate, and switch characters.

Do not hardcode appearance settings into rendering logic.

==================================================
7. ANIMATION ENGINE
==================================================

Build a proper animation system rather than a collection of unrelated animations.

Required capabilities:

- Idle.
- Walking.
- Running.
- Jumping.
- Falling.
- Landing.
- Sitting.
- Lying down.
- Sleeping.
- Looking around.
- Looking at the cursor.
- Waving.
- Stretching.
- Yawning.
- Playing.
- Climbing.
- Hanging.
- Reacting to interactions.

The system must support:

1. State machines.
2. Animation blending.
3. Smooth transitions.
4. Interruptible animations.
5. Procedural movement.
6. Secondary motion.
7. Facial expression transitions.
8. Context-dependent animations.

Hair, clothing, and accessories should have secondary movement where practical.

Use lightweight physics-inspired animation rather than expensive simulation unless justified.

Do not allow incompatible animations to execute simultaneously without an explicit blending or priority system.

Design animations to be extensible.

==================================================
8. BEHAVIOR AND PERSONALITY ENGINE
==================================================

The character must have a distinct and evolving personality.

Initial personality characteristics:
- Energetic.
- Playful.
- Calm.
- Gentle.
- Curious.
- Adaptive.

The user should be able to adjust the character's activity level.

Implement a behavioral system that considers:
- Current character state.
- Time since last interaction.
- Recent user interactions.
- Environmental context.
- Personality traits.
- Action cooldowns.
- Available screen space.
- User-configured activity level.

Avoid completely random behavior.

Use weighted action selection with suitable constraints.

Examples:
- Occasionally look at the cursor.
- Walk around when idle.
- Explore screen boundaries.
- Sit down and rest.
- Sleep after a period of inactivity.
- React to being clicked or dragged.
- Play with the cursor.
- Return to a preferred resting location.
- Respond to changes in the desktop environment when permitted.

PERSONALITY ADAPTATION:

Allow behavioral tendencies to evolve gradually through user interaction.

Possible internal parameters:
- Affection.
- Trust.
- Curiosity.
- Energy.
- Playfulness.
- Familiarity.

These are behavioral simulation parameters, not psychological claims.

Avoid aggressive or intrusive behavior.

Never interrupt important user activity without explicit configuration.

The character must respect quiet hours and user-defined focus periods.

AI integration is NOT required in the initial version.

However, design a clean interface that can support a future local AI behavior provider without requiring a major architectural rewrite.

==================================================
9. DESKTOP INTERACTION
==================================================

The character should interact with the actual desktop environment.

Required capabilities, subject to platform support:

- Freely move across the screen.
- Walk along screen boundaries.
- Stand or sit on window edges.
- Climb window boundaries.
- Jump between windows.
- Interact with taskbar or dock where technically possible.
- Detect window movement.
- React to window opening.
- React to window closing.
- React to minimization.
- Detect the active window when permitted.

Implement desktop integration through platform-specific adapters.

Do not put platform-specific APIs directly into the character behavior engine.

The desktop adapter should expose normalized information such as:
- Screen geometry.
- Monitor geometry.
- Window bounds.
- Window state.
- Active window metadata.
- Available interaction capabilities.

IMPORTANT:

Linux Wayland may prevent some cross-window operations.

When an operation is unavailable:
- Detect the limitation.
- Provide an alternative behavior.
- Do not crash.
- Do not attempt to bypass security restrictions.

Character movement must respect screen boundaries and avoid unexpected disappearance.

==================================================
10. WINDOW AND INPUT MANAGEMENT
==================================================

Implement a configurable desktop overlay.

Support:
- Transparent background.
- Borderless window.
- Always-on-top.
- Click-through mode.
- Interactive character hit-testing.
- Dragging the character.
- Multiple display configurations.
- DPI scaling.
- Position persistence.

Provide multiple display modes:

1. Always visible.
2. Temporarily hidden.
3. Interactive only.
4. Reduced interaction during fullscreen.
5. Focus-friendly mode.

Never steal keyboard focus unexpectedly.

Click-through must be implemented carefully so that users can interact with applications behind the character.

The character must remain responsive when the user intentionally interacts with it.

==================================================
11. MULTI-CHARACTER SYSTEM
==================================================

The architecture must support:

- One active character.
- Multiple saved characters.
- Character switching.
- Multiple simultaneous characters.

Multiple characters should eventually be capable of:
- Interacting with one another.
- Sharing screen space.
- Performing coordinated actions.
- Having separate personalities.
- Having separate appearance configurations.

Do not force simultaneous multi-character rendering into the first milestone.

Implement the architecture so that it can be added without rewriting the core.

Manage resource consumption when multiple characters are active.

==================================================
12. PRODUCTIVITY FEATURES
==================================================

Implement the following utilities as independent modules:

- Clock.
- Reminders.
- Notifications.
- Pomodoro timer.
- Focus sessions.
- Break reminders.

The character should be able to express utility events through animations.

Examples:
- Notify the user with a small gesture.
- Display a reminder bubble.
- Celebrate completion of a focus session.
- Encourage the user to take a break.

All notifications must be configurable.

Avoid excessive notifications.

These utilities must work independently of the behavior engine.

==================================================
13. PLUGIN AND MOD SYSTEM
==================================================

Design a secure and extensible plugin architecture.

Support two extension categories.

A. Script Plugins
- Lightweight scripting.
- Sandboxed execution.
- Controlled API access.
- Resource limits.
- Permission management.

B. Native Plugins
- Native extension interfaces.
- Explicit permissions.
- Version compatibility.
- Crash isolation where practical.

Plugin capabilities may include:
- New character actions.
- New animations.
- Behavior extensions.
- Utility extensions.
- Character skins.
- Custom interactions.

Define a stable plugin API.

Include:
- Plugin manifest.
- Versioning.
- Dependency declarations.
- Permission declarations.
- Lifecycle hooks.
- Error handling.
- Logging.

Never execute downloaded or third-party plugins without explicit user authorization.

Native plugins must not automatically receive unrestricted access to the host application.

Document the plugin development process.

==================================================
14. PRIVACY AND SECURITY
==================================================

Privacy must be a core architectural requirement.

Default to minimal data collection.

Create individual permissions for:
- Window metadata access.
- Active window detection.
- Desktop context awareness.
- Behavioral history.
- Notifications.
- Plugin capabilities.

Do not collect:
- Keystroke contents.
- Passwords.
- Clipboard contents.
- Screenshots.
- Application document contents.

Unless a future feature explicitly requires additional data and the user separately authorizes it, do not access these sources.

Store personal configuration locally.

Do not require a cloud account.

Do not send user activity data to external servers.

Provide controls to:
- Disable desktop awareness.
- Clear behavioral history.
- Disable personality adaptation.
- Disable plugins.
- Reset application settings.

Security boundaries must be documented.

==================================================
15. PERFORMANCE ENGINEERING
==================================================

Performance is a first-class requirement.

The application must remain lightweight and must not noticeably interfere with normal computer usage.

Reference development hardware:
- AMD Ryzen 5 PRO 3500U.
- 16 GB RAM.
- Radeon Vega 8.
- Linux Mint.
- Windows 11.

Use this hardware as a practical performance target.

Design an adaptive performance system.

Possible operating states:

ACTIVE:
- Full animation.
- Approximately 30-60 FPS when appropriate.

IDLE:
- Reduced FPS.
- Event-driven updates.
- Minimal background processing.

SLEEPING:
- Minimal animation.
- Very low update frequency.

BACKGROUND:
- Avoid unnecessary rendering.
- Suspend work when appropriate.

INTERACTIVE:
- Temporarily increase responsiveness.

Performance techniques:
- Event-driven architecture.
- Avoid unnecessary polling.
- Avoid unnecessary allocations.
- Cache vector geometry.
- Cache reusable rendering resources.
- Minimize redundant redraws.
- Use efficient hit-testing.
- Avoid expensive physics.
- Release unused resources.
- Avoid unnecessary background threads.

Define measurable performance budgets after the initial technology benchmark.

Suggested initial targets:
- Idle CPU: average below approximately 1% on the reference machine after stabilization.
- Idle RAM: aim for below 100-150 MB for the initial application, where feasible.
- Active animation: smooth 30-60 FPS.
- No persistent high-frequency processing while idle.

These are engineering targets, not guarantees.

Measure actual results.

Report:
- CPU usage.
- RAM usage.
- Idle resource consumption.
- Active animation resource consumption.
- FPS.
- Startup time.
- Multi-character performance.

Do not optimize blindly.

Profile actual bottlenecks before introducing complexity.

==================================================
16. USER INTERFACE
==================================================

The application should have a lightweight configuration interface.

Required sections:

- General settings.
- Character management.
- Character customization.
- Animation settings.
- Behavior settings.
- Desktop interaction settings.
- Multi-monitor settings.
- Productivity tools.
- Plugin management.
- Privacy and permissions.
- Performance settings.

The desktop character must remain visually separate from the settings interface.

The configuration interface should be easy to use.

Avoid unnecessary visual complexity.

==================================================
17. DEVELOPMENT METHODOLOGY
==================================================

You are expected to operate autonomously.

Do not simply produce a development plan and wait for the user.

Research, make reasonable engineering decisions, implement, test, debug, and continue.

However, divide development into independent milestones.

Every milestone must produce a working application.

Suggested milestones:

MILESTONE 0 — Research and Technical Validation
- Evaluate technology stacks.
- Test transparent windows.
- Test input handling.
- Test rendering performance.
- Investigate Linux and Windows limitations.
- Document architecture decisions.

MILESTONE 1 — Desktop Application Foundation
- Application lifecycle.
- Cross-platform window.
- Transparent background.
- Always-on-top.
- Basic mouse interaction.
- Settings foundation.
- Build and launch successfully.

MILESTONE 2 — Character Rendering Engine
- Procedural/vector rendering.
- Character body parts.
- Layer management.
- Basic facial expressions.
- Character configuration.
- Render a complete recognizable chibi character.

MILESTONE 3 — Animation Engine
- Skeleton.
- Animation state machine.
- Idle.
- Walking.
- Running.
- Jumping.
- Sitting.
- Sleeping.
- Smooth transitions.

MILESTONE 4 — Desktop Movement
- Screen boundaries.
- Window edge detection.
- Dragging.
- Cursor interaction.
- Platform adapters.
- Multi-monitor support.

MILESTONE 5 — Behavior Engine
- Personality.
- Autonomous actions.
- Action scheduling.
- Behavioral adaptation.
- Context-aware reactions.

MILESTONE 6 — Customization
- Presets.
- Skins.
- Character editor.
- Appearance configuration.
- Character saving and loading.

MILESTONE 7 — Productivity Features
- Reminders.
- Notifications.
- Pomodoro.
- Clock.
- Focus mode.

MILESTONE 8 — Multi-Character and Plugin System
- Character switching.
- Multiple active characters.
- Plugin SDK.
- Script sandbox.
- Native extension interfaces.

MILESTONE 9 — Optimization and Distribution
- Performance profiling.
- Memory optimization.
- Stability testing.
- Linux packaging.
- Windows packaging.
- Documentation.
- Release preparation.

You may reorganize these milestones if there is a strong technical reason.

Do not implement everything in one enormous code-generation operation.

==================================================
18. QUALITY ASSURANCE
==================================================

Testing is mandatory.

For every milestone:

1. Build the application.
2. Run it.
3. Execute relevant tests.
4. Inspect logs.
5. Verify actual behavior.
6. Fix discovered bugs.
7. Re-run regression tests.
8. Document results.

Use appropriate testing methods:
- Unit tests.
- Integration tests.
- Rendering tests.
- Animation tests.
- Platform integration tests.
- Performance tests.
- Regression tests.

Do not claim a feature is complete merely because its source code exists.

A feature is complete only when its expected behavior has been verified.

Distinguish between:
- Implemented.
- Build verified.
- Automated test verified.
- Manually verified.
- Not testable in the current environment.

Do not claim Windows testing was successful if only Linux testing was performed.

Use CI where practical to validate both Linux and Windows builds.

Create automated regression tests for previously fixed bugs.

Never silently ignore compiler warnings or runtime errors.

==================================================
19. CODE QUALITY AND MAINTAINABILITY
==================================================

Requirements:

- Clear module boundaries.
- Consistent naming.
- Small and understandable functions.
- Explicit interfaces.
- Strong typing where supported.
- Appropriate error handling.
- No unnecessary global state.
- No duplicated business logic.
- No unnecessary dependencies.
- No unexplained magic numbers.
- No placeholder implementations presented as complete features.

Avoid:
- Giant source files.
- Monolithic classes.
- Excessive abstraction.
- Premature optimization.
- Unnecessary frameworks.
- Temporary hacks becoming permanent architecture.

Use comments to explain complex reasoning, not to restate obvious code.

Maintain a clear project structure.

==================================================
20. DOCUMENTATION
==================================================

Create and maintain:

README.md
AGENTS.md
docs/ARCHITECTURE.md
docs/TECH_STACK.md
docs/ROADMAP.md
docs/TESTING.md
docs/PERFORMANCE.md
docs/PLATFORM_COMPATIBILITY.md
docs/PLUGIN_DEVELOPMENT.md
docs/CHARACTER_ENGINE.md
docs/DECISIONS/

Include:
- Installation instructions.
- Build instructions.
- Run instructions.
- Architecture overview.
- Module descriptions.
- Development workflow.
- Known limitations.
- Platform compatibility.
- Testing instructions.

AGENTS.md must contain concise project-specific instructions for future AI coding sessions.

Update documentation whenever architectural decisions or supported capabilities change.

==================================================
21. AUTONOMOUS WORK RULES
==================================================

You must behave as an autonomous engineering agent.

Your workflow:

1. Inspect the current environment.
2. Confirm the project directory.
3. Check available tools and dependencies.
4. Research relevant documentation.
5. Make architectural decisions.
6. Create the project structure.
7. Implement the current milestone.
8. Build and test.
9. Inspect failures.
10. Fix bugs.
11. Benchmark where appropriate.
12. Update documentation.
13. Move to the next milestone.

Do not stop after creating documentation or a skeleton project.

Do not ask the user to make decisions that can reasonably be made through research and engineering judgment.

Ask for clarification only when:
- A decision is genuinely blocking implementation.
- An operation could destroy user data.
- An action requires sensitive permissions.
- A major product requirement must be changed.

Never execute destructive commands without authorization.

Do not overwrite unrelated files.

Do not install unnecessary dependencies.

Do not download unlicensed character assets.

Do not claim that a feature works without verification.

Maintain a concise development log.

After each milestone, report:
- What was implemented.
- Files and modules created or changed.
- Build results.
- Tests executed.
- Performance measurements where applicable.
- Known limitations.
- Remaining work.

==================================================
22. FINAL ACCEPTANCE CRITERIA
==================================================

The project should ultimately satisfy the following:

[ ] Runs as a real desktop application on Linux.
[ ] Runs as a real desktop application on Windows.
[ ] Has a documented macOS extension strategy.
[ ] Displays a transparent desktop character.
[ ] Supports mouse interaction.
[ ] Has a code-first character rendering engine.
[ ] Supports editable character components.
[ ] Supports customizable skins.
[ ] Has a proper animation state machine.
[ ] Supports smooth animation transitions.
[ ] Has natural autonomous behaviors.
[ ] Has configurable personality.
[ ] Supports desktop interaction with capability-based fallbacks.
[ ] Supports multiple monitors.
[ ] Supports multiple saved characters.
[ ] Can display multiple active characters.
[ ] Has productivity utilities.
[ ] Has a secure plugin architecture.
[ ] Has configurable privacy permissions.
[ ] Has measurable performance benchmarks.
[ ] Has automated tests.
[ ] Has installation and build documentation.

Not every acceptance criterion must be implemented in the first milestone.

However, every milestone must produce a working, testable application.

==================================================
23. FIRST ACTION
==================================================

Start with MILESTONE 0.

Do not immediately generate large amounts of application code.

First:

1. Inspect the development environment.
2. Research viable technology stacks.
3. Compare cross-platform capabilities.
4. Identify the most difficult technical risks.
5. Build small proof-of-concept tests for transparent windows, mouse interaction, vector rendering, and desktop integration.
6. Benchmark relevant approaches.
7. Select the architecture.
8. Document the decisions.
9. Present a concise implementation plan.
10. Continue directly into MILESTONE 1 once the critical technical decisions have been validated.

Your ultimate goal is not to create a quick desktop pet demo.

Your goal is to engineer a lightweight, beautiful, extensible, stable, and genuinely interactive Virtual Companion platform.

Prioritize correctness, real functionality, performance, and maintainability over the number of features implemented.
