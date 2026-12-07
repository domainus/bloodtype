# Roadmap

Rycast is not aiming for Raycast parity. This is the order we expect to build the core launcher in, and the lane each piece belongs to (`ARCHITECTURE.md` §2). [Tinycast](https://github.com/abue-ammar/tinycast) (Swift, macOS) is the reference for how each behaves and stays fast; its folder is in the last column.

| Piece | Lane | Notes | Tinycast reference |
| --- | --- | --- | --- |
| App index and launch | B `features/apps` | Off-thread index of installed apps, cached snapshot for an instant first frame, icons loaded lazily | `Features/Launcher` |
| Ranking with frecency | C `crates/rycast-search` | Score boost for recent and frequent picks, persisted | `Palette/` |
| Plugin list and detail views | contract + runtime | `ctx:AddList` and views as reusable contract primitives, not per-feature nodes | `Features/Extensions` |
| Calculator | A or B | Inline result row as you type | `Features/Calculator` |
| Clipboard history | B `features/clipboard-history` | OS clipboard watcher, local store | `Features/Clipboard` |
| Quicklinks and snippets | A `plugins/` | Pure JS over a plugin store | `Features/Quicklinks`, `Features/Snippets` |
| Window management | B `features/windows` | OS FFI; goes in the arch-check unsafe allowlist with a reason | `Features/WindowManagement` |
| Hotkeys per command | kernel | Bind any command to a global chord | `Features/HotKeys` |
| Plugin hot reload | runtime | `rune-psychoscript`'s `watch` feature (`Script::watch`, hot state carried across) replaces the manual Reload Plugins command | n/a |
| Settings | B `features/settings` | Preferences, plugin preferences, shortcut editor | `Features/Settings` |
