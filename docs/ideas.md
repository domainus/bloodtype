# Ideas

Loose ideas for down the road, written down so they don't get lost. None of this is a commitment or a plan: some may never happen, and the less certain ones are marked as such. Committed work lives in [`roadmap.md`](roadmap.md).

## AI

### Quick AI

- Built (Dec 9) on OpenCode, with Blood Type's commands as its tools: see [`roadmap.md`](roadmap.md).

### Blood Type changes itself

- Ask the AI, from inside the app, to write a new plugin (or change an existing one) and have it do it.
- Plugins are JS and hot-reload, so the result would show up right there in the launcher.

### Blood Type's actions as AI tools

- Expose what Blood Type can do (change a setting, run a command, act inside a plugin, and so on) as tools an AI can call, maybe through an MCP server of Blood Type's own.
- Then one request could chain several of those together ("change this setting, then do this thing in that plugin"), because the app already knows how to do each step and just exposes it.
- Still vague; no concrete example yet.
- Quick AI now offers OpenCode the control commands as MCP tools (`rycast_control::tools`); a stdio `bloodtype mcp` for other clients is on the roadmap.

### Chain actions into one command or hotkey

- Built (Dec 9) as plain plugin commands: services for what the computer does, `BloodType.Run` for everything Blood Type does (see [`roadmap.md`](roadmap.md)). Quick AI writes them with the bloodtype skill.
- Still open: the Hex version (a Hex plugin as the text source, then `ai.open` as in Explain Selection), and maybe a no-code chain builder on top of `BloodType.Run` someday.

### OpenCode integration

- Quick AI is a client of the local OpenCode service (Dec 9). Still open: whether chats should also be openable in OpenCode itself (Ryan said no for now).

## Other features already on the list

- **Open camera:** like Raycast's and Tinycast's camera command.
- **File search:** shipped as a stopgap over Spotlight (Nanolight's approach); a Tinycast-style index of our own, and something better than `plocate` on Linux, are the likely next step. See [`roadmap.md`](roadmap.md#file-search-a-stopgap-likely-replaced).
- **Calculator:** deferred for now; see [`roadmap.md`](roadmap.md).
  - Idea: make the calculator pluggable, so people can extend it with their own plugins.
