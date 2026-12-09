# Ideas

Loose ideas for down the road, written down so they don't get lost. None of this is a commitment or a plan: some may never happen, and the less certain ones are marked as such. Committed work lives in [`roadmap.md`](roadmap.md).

## AI

### Quick AI (likely first)

- Ask a question straight from the launcher and get an answer back.
- Follow-up questions in the same conversation, the way Tinycast and Raycast already do it.

### Rycast changes itself

- Ask the AI, from inside the app, to write a new plugin (or change an existing one) and have it do it.
- Plugins are JS and hot-reload, so the result would show up right there in the launcher.

### Rycast's actions as AI tools

- Expose what Rycast can do (change a setting, run a command, act inside a plugin, and so on) as tools an AI can call, maybe through an MCP server of Rycast's own.
- Then one request could chain several of those together ("change this setting, then do this thing in that plugin"), because the app already knows how to do each step and just exposes it.
- Still vague; no concrete example yet.
- Related: the `rycast <command>` CLI over the local socket already covers every user-facing action ([`cli.md`](cli.md)), and an MCP adapter over it was considered and deferred.

### Chain actions into one command or hotkey

- Script several things together so they run as one command or one shortcut.
- Example: if you use Hex for dictation, make a Hex plugin for Rycast, then bind a hotkey that starts Hex listening right away and sends what you said to Quick AI.

### OpenCode integration (least sure)

- Pain point: AI work is split between OpenCode and whatever the launcher does, with no connection between them.
- Maybe Rycast could act as a client to an OpenCode server somehow. Not sure yet what that would mean or involve, or whether it makes sense at all.

## Other features already on the list

- **Open camera:** like Raycast's and Tinycast's camera command.
- **File search:** shipped as a stopgap over Spotlight (Nanolight's approach); a Tinycast-style index of our own, and something better than `plocate` on Linux, are the likely next step. See [`roadmap.md`](roadmap.md#file-search-a-stopgap-likely-replaced).
- **Calculator:** deferred for now; see [`roadmap.md`](roadmap.md).
  - Idea: make the calculator pluggable, so people can extend it with their own plugins.
