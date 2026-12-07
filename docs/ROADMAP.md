# Roadmap and milestone status

| Milestone | State |
|---|---|
| 0 Research/spikes | Done (TECH_STACK, ADRs). Only Linux/X11 could be spiked |
| 1 Foundation (window, always-on-top, mouse, settings) | Done on X11; settings window (`mochi-settings`) available |
| 2 Character rendering | Done |
| 3 Animation engine | Done |
| 4 Desktop movement | Done on X11 (screen floor/walls, window tops, climb, hang, jump, drag/throw, multi-monitor world). Windows: C |
| 5 Behavior engine | Done |
| 6 Customization | Data model, skins, presets, generation, save/load/duplicate and graphical editor (colors, styles, accessories, layer order, live preview) **done** |
| 7 Productivity | Done (menu, `mochi remind`); no GUI for reminders |
| 8 Multi-character and plugins | Multi-character done (max 8, no interaction between them); plugin host + CLI done |
| 9 Optimization/distribution | Profiling done on Linux VM; CI builds binaries; tag-triggered release workflow (tar.gz/zip, untested until the first tag); no installers yet |

## Next (priority order)
1. Settings polish: drag-and-drop layer ordering, reminder list editor, import/export of characters, per-plugin permission dialog.
2. Verify and fix on real Windows 11 and on Linux Mint (Cinnamon/X11): transparency, taskbar skip, DPI, WM hints.
3. Packaging: `.deb`/AppImage, Windows zip/MSI, autostart option.
4. System tray / status icon without GTK.
5. Character-to-character interaction; plugin-registered actions and animations wired into the runner.
6. macOS adapter; optional SVG asset pipeline; GPU presenter; OS-level sandbox for native plugins.
