# Roadmap

Rycast is not aiming for Raycast parity. This is the order we expect to build the core launcher in, and the lane each piece belongs to (`ARCHITECTURE.md` §2). [Tinycast](https://github.com/abue-ammar/tinycast) (Swift, macOS) is the reference for how each behaves and stays fast; its folder is in the last column.

| Piece | Lane | Notes | Tinycast reference |
| --- | --- | --- | --- |
| App index and launch | done: `rycast-catalog`, `rycast-os`, `apps/desktop/src/catalog` | Rescanned off-thread on every open, snapshot on disk for an instant first frame, icons cached to disk | `Features/Launcher` |
| Ranking with frecency and aliases | done: `rycast-search`, `rycast-catalog`, `rycast-store` | Usage and aliases persisted; ⌘K → Set Alias / Reset Ranking | `Palette/` |
| Plugin views | done: contract 0.2 (0.3 now) | `AddView` list, grid, detail and form on a back stack; `AddItems`, `AddFallback`, `AddBackgroundTask`, `AddTextTrigger`, `AddPreference`; permissions from `plugin.toml` | `Features/Extensions` |
| File search | done (stopgap): `plugins/files`, `apps/desktop/src/files`, `rycast-os` | Spotlight asked the way Nanolight does (see below); up to 5 files in root search, a Search Files command, ⌘↵ Show in Finder, Copy Path / Name. Linux asks `plocate` once | `Features/FileSearch` |
| Calculator | core done: `rycast-calc`, `apps/desktop/src/calc`, `ctx.AddCalc` | The answer is root search's first row (↵ copies, ⌘↵ pastes; `rycast calc`). The core knows SI units, dates, zones and arithmetic; percent, spoken math, finance, currency, extra units and dates phrases come as built-in plugins (`docs/calculator.md`) | `Features/Calculator` |
| Clipboard history | A `plugins/` | The engine is done (clipboard watcher, `clipboard.read` permission); the plugin is next | `Features/Clipboard` |
| Quicklinks and snippets | done: `plugins/quicklinks`, `plugins/snippets` | Pure JS over `Store`; a quicklink with `{query}` takes the text typed after its keyword (`ItemSpec.argument`); snippets use `AddTextTrigger` | `Features/Quicklinks`, `Features/Snippets` |
| System commands | done: `plugins/system` | Lock, sleep, restart, shut down, log out, Trash, dark mode, hidden files, volume over the named `System` actions; the session-ending ones and Empty Trash confirm first | `Features/SystemActions` |
| Window management | A `plugins/` | The engine is done (`Windows` service over Accessibility, in `rycast-os`); the plugin is next | `Features/WindowManagement` |
| Hotkeys per command | done: kernel `HotkeyRegistry` | Bind any item to a global chord (⌘K → Set Hotkey, Settings → Hotkeys) | `Features/HotKeys` |
| Plugin hot reload | runtime | `rune-psychoscript`'s `watch` feature (`Script::watch`, hot state carried across) replaces the manual Reload Plugins command | n/a |
| Open Camera | done: `rycast-os` `camera`, `apps/desktop/src/camera` | Mirrored live preview in the panel; ↵ saves a photo to Pictures, ⌘C copies it, ⌘N switches cameras, ⌘M mirrors; `rycast camera …`. macOS only for now (Linux needs a V4L2 backend) | `Features/Camera` |
| Quick AI | done: `rycast-ai`, `apps/desktop/src/ai` | Questions go to the user's local OpenCode service (its desktop app's, or `opencode serve --service`) with their default model; ⇥ or "Ask AI" from root search asks in a new chat, ↵ sends, ⌘↵ pastes the answer, opening Quick AI empty after 5 idle minutes starts a new chat, Chat History. Rycast's control commands are offered to OpenCode as MCP tools over its client-MCP WebSocket, so a question can act (Code Mode sees `tools.rycast.*`); only OpenCode's own permission requests show. `rycast ai …`; `scripts/fake-opencode.mjs` stands in for OpenCode | `Features/AI` |
| Command chaining | done: contract 0.3, `rycast-control`'s table | A chain is a plugin command: services for what the computer does (selection, clipboard, paste, HTTP), `Rycast.Run(command, args)` for everything Rycast does, from the same table as the CLI and Quick AI's tools, typed in `rycast.d.ts`. Headless `ai.ask` answers in a session of its own; commands take typed text (`argument`). Demo: Explain Selection (selection → `ai.open`) | Raycast AI Commands, `Tinycast/Features/QuickActions/` |
| `rycast mcp` (stdio MCP server) | later | The same tool table served over stdio, so any MCP client (Claude Code, OpenCode sessions in other folders) can drive Rycast. Not in a hurry (Ryan, Dec 9) | n/a |
| More AI providers | later | Anthropic's API directly after OpenCode, behind the same chat and transcript | `Features/AI` |
| Settings | done: `apps/desktop/src/settings` | General, Hotkeys (shortcut editor), Extensions (permissions, preferences), Aliases | `Features/Settings` |

## File search: a stopgap, likely replaced

File search follows [Nanolight](https://github.com/justrach/nanolight) (`src/files.zig`, MIT): no index of our own. On macOS it asks Spotlight (`mdfind -onlyin`) up to four times per query, strictest first (exact name, prefix, word start, letters in order), each bounded (256 lines, 500 ms, 2 s in all) and ended early by a newer keystroke, then ranks the names with Rycast's own matcher. It was chosen to ship small (Ryan, Dec 9); the research is in the project's `design/file-search-research.md`.

- **Probably replaced eventually** by a Tinycast-style index of our own (`Tinycast/Features/FileSearch/`): a helper process crawls the chosen folders into a compact mapped file, FSEvents keeps it current, and every keystroke searches in process in a few milliseconds, with a Recent list on an empty query. The `Files` service and the plugin stay; only `rycast_os::files` and `apps/desktop/src/files` change.
- **Linux needs something better than `plocate`:** it may not be installed, and it is only as fresh as its daily `updatedb`. The same own-index plan fits Linux (crawl with `read_dir`; inotify, or a background rescan, for freshness).

