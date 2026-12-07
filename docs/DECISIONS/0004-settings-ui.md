# ADR 0004: Settings interface

Status: partially implemented.

The companion process must stay tiny, so a settings UI must not live in it. The plan is a separate `mochi-settings` binary
(egui) that edits `config.toml` and character JSON through the same library crates; the running app already hot-reloads the config.
Until it exists, settings are file-based plus the in-app context menu and `mochi` subcommands. **This is the largest known gap against the spec.**
