# Plugin development

Plugins live in `<data dir>/plugins/<folder>/` (`mochi paths`). They are **off by default**: set `privacy.plugins_enabled = true`,
then authorize each plugin: `mochi plugin list`, `mochi plugin allow <id>` (shows permissions), `mochi plugin allow <id> --yes`.
A grant is bound to the manifest hash; editing the manifest (e.g. asking for more permissions) revokes consent until you re-authorize.

## Manifest (`manifest.toml`)
```toml
id = "me.hello"              # 3-48 chars: a-z 0-9 - _ .
name = "Hello"
version = "1.0.0"
api_version = "1.0"          # host API is 1.0; a different major is rejected
kind = "script"              # or "native"
entry = "main.rhai"          # relative path inside the folder (no .. / absolute)
permissions = ["interaction", "animation"]
# dependencies = [{ id = "other.plugin", min_version = "1.0.0" }]
```
Permissions: `character_action`, `animation`, `behavior`, `interaction` (speech bubbles), `window_metadata`, `plugin_storage`.

## Script plugins (rhai)
Optional hooks: `on_load()`, `on_tick(dt)`, `on_event(name)`. The app currently delivers `on_event("click")`.
Host functions (only present if granted): `log(text)`, `say(text)` [interaction], `gesture(name)`, `expression(name)` [animation],
`request_action(name)` [character_action], `register_action(name, weight)` [behavior].
Gestures: wave, stretch, yawn, look_around, surprise, happy, shy, notify, celebrate. Expressions: neutral, happy, excited, sad, surprised, sleepy, shy, annoyed.
```rhai
fn on_event(name) {
    if name == "click" { say("Hello!"); gesture("wave"); }
}
```
Sandbox: no imports, no `eval`, no clock, no file/network access; 200,000 operations and 50 ms per call, bounded recursion/strings/arrays; 64 KB source;
at most 32 commands per call; text is stripped of control characters and truncated to 200 chars. Errors are logged and never crash the app.

## Native plugins (separate process)
`kind = "native"`, `entry` is an executable. Protocol: one JSON object per line on stdin/stdout (max 64 KB per line).
1. Host sends `{"type":"hello","host_api":"1.0","granted":[...]}`; the plugin must answer within 2 s with `{"type":"hello","api":"1.0","id":"<same id>"}`.
2. Host sends `{"type":"event","name":"click"}`; the plugin may reply with `{"type":"request","cmd":"say","text":"..."}` (cmds: log, say, action, gesture, expression, register_action).
3. Requests without the matching permission, garbage lines, floods and oversized lines count as violations; after 5 the process is killed.
A plugin crash only ends that process. See `crates/mochi-plugin/src/bin/mochi-native-example.rs` for a reference implementation.

**Security note:** native plugins are not OS-sandboxed (no seccomp/job objects yet), so they can do anything the user account can. Only authorize native plugins you trust. Script plugins are sandboxed.
