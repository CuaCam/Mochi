# ADR 0003: Plugin isolation

Status: accepted.

- **Script plugins** run in rhai with modules, `eval`, clock and I/O removed; hard limits on operations (200k), call time (50 ms),
  string/array/map size and recursion; host functions exist only when the matching permission is granted; scripts only *queue*
  commands which the host validates.
- **Native plugins** are *separate processes* speaking JSON-lines on stdio, not `dlopen`ed libraries. A crash cannot take down the
  host, memory is not shared, and every request is checked against the user's grants. Misbehavior (flooding, oversized lines,
  garbage, forbidden commands) is counted and the process is killed.
- Consent is bound to plugin id **and** manifest hash; any change to the manifest requires re-consent. Nothing runs unless
  `privacy.plugins_enabled` is true. OS-level sandboxing of native processes (seccomp, job objects) is *not* implemented;
  native plugins therefore run with the user's OS privileges and should be treated as trusted code. This is documented in PLUGIN_DEVELOPMENT.md.
