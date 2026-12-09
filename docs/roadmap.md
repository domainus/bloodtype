# Roadmap

Rycast is not aiming for Raycast parity. This is the order we expect to build the core launcher in, and the lane each piece belongs to (`ARCHITECTURE.md` §2). [Tinycast](https://github.com/abue-ammar/tinycast) (Swift, macOS) is the reference for how each behaves and stays fast; its folder is in the last column.

| Piece | Lane | Notes | Tinycast reference |
| --- | --- | --- | --- |
| App index and launch | done: `rycast-catalog`, `rycast-os`, `apps/desktop/src/catalog` | Rescanned off-thread on every open, snapshot on disk for an instant first frame, icons cached to disk | `Features/Launcher` |
| Ranking with frecency and aliases | done: `rycast-search`, `rycast-catalog`, `rycast-store` | Usage and aliases persisted; ⌘K → Set Alias / Reset Ranking | `Palette/` |
| Plugin views | done: contract 0.2 | `AddView` list, grid, detail and form on a back stack; `AddItems`, `AddFallback`, `AddBackgroundTask`, `AddTextTrigger`, `AddPreference`; permissions from `plugin.toml` | `Features/Extensions` |
| Calculator | A or B | Inline result row as you type | `Features/Calculator` |
| Clipboard history | A `plugins/` | The engine is done (clipboard watcher, `clipboard.read` permission); the plugin is next | `Features/Clipboard` |
| Quicklinks and snippets | done: `plugins/quicklinks`, `plugins/snippets` | Pure JS over `Store`; a quicklink with `{query}` takes the text typed after its keyword (`ItemSpec.argument`); snippets use `AddTextTrigger` | `Features/Quicklinks`, `Features/Snippets` |
| System commands | done: `plugins/system` | Lock, sleep, restart, shut down, log out, Trash, dark mode, hidden files, volume over the named `System` actions; the session-ending ones and Empty Trash confirm first | `Features/SystemActions` |
| Window management | A `plugins/` | The engine is done (`Windows` service over Accessibility, in `rycast-os`); the plugin is next | `Features/WindowManagement` |
| Hotkeys per command | done: kernel `HotkeyRegistry` | Bind any item to a global chord (⌘K → Set Hotkey, Settings → Hotkeys) | `Features/HotKeys` |
| Plugin hot reload | runtime | `rune-psychoscript`'s `watch` feature (`Script::watch`, hot state carried across) replaces the manual Reload Plugins command | n/a |
| Open Camera | done: `rycast-os` `camera`, `apps/desktop/src/camera` | Mirrored live preview in the panel; ↵ saves a photo to Pictures, ⌘C copies it, ⌘N switches cameras, ⌘M mirrors; `rycast camera …`. macOS only for now (Linux needs a V4L2 backend) | `Features/Camera` |
| Settings | done: `apps/desktop/src/settings` | General, Hotkeys (shortcut editor), Extensions (permissions, preferences), Aliases | `Features/Settings` |
