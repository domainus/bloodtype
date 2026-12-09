---
name: Rycast
description: Use this skill for any question about Rycast itself, the user's keyboard launcher, and before making or changing a Rycast plugin. That covers plugins that add launcher commands, list/grid/detail/form views, searchable items, fallbacks, background tasks, settings, text expansion, and calculator units, functions, phrases and conversions. Also use it for Rycast's hotkeys, aliases, preferences, permissions and the rycast CLI. A "plugin" here means a Rycast plugin, not a Claude Code, OpenCode or editor plugin.
---

# Rycast

Rycast is the user's keyboard launcher (a Raycast alternative). Its plugins are small folders of
CommonJS JavaScript that Rycast runs in a sandbox. This is an index: read the reference file a
section points to before writing code, read it completely, and never guess an API, a field or a
calculator rule that isn't written down.

Reference files are in this skill's `references/` folder, next to this file:
`references/writing-a-plugin.md`, `references/api.md`, `references/calculator.md`,
`references/rycast.d.ts`.

## Talking to Rycast

Rycast's tools (Quick AI: `tools.rycast.*` in Code Mode) and its CLI (`rycast …`) are the same
commands. Use whichever you have.

| Job | Tool | CLI |
|---|---|---|
| What's loaded, and plugin errors | `status`, `plugins_list` | `rycast status`, `rycast plugins` |
| Read a plugin's files | `plugin_files` | `rycast plugins files ID` |
| Create or replace one of the user's plugins | `plugin_save` | `rycast plugins save ID DIR` |
| Delete one of the user's plugins | `plugin_delete` | `rycast plugins delete ID` |
| Ask the calculator (with every reading) | `calc` (`explain: true`) | `rycast calc QUERY --explain` |
| Search like the launcher, run an action | `search`, `run` | `rycast search QUERY`, `rycast run ACTION` |
| What a plugin logged, toasted or threw | `plugin_log` | `rycast plugins log ID` |

`rycast help` lists every CLI command.

## Making or changing a plugin

1. Read `references/writing-a-plugin.md` completely. For calculator plugins also read
   `references/calculator.md` completely. Look up every service and spec you use in
   `references/api.md` (or `references/rycast.d.ts`).
2. Read a built-in plugin that does something similar with `plugin_files`: `hello` (a command, a
   list view with a detail view and a form, a fallback, the clipboard), `quicklinks` (items that
   take typed text, Store, forms), `clipboard-history` (a background task, a list view with
   detail), `units` and `percent` (calculator units and phrases), `dates` (calculator time zones
   and dates), `currency` (a calculator table refreshed over HTTP).
3. Built-in plugins are read-only. Never try to change one or reuse its id or names. Make a new
   plugin with its own id; calculator sets may use names other plugins define.
4. Save the whole plugin with `plugin_save` (every file, every time) and read its answer:
   `loaded`, `errors` and `calc_errors` must be clean.
5. Try it: `calc` the queries the user would type, `run` the commands (`plugin:<id>.<command>`)
   and then read `plugin_log` (a command's toasts and errors only show there), `search` for the
   titles. Fix and save again until it works, then tell the user what to type and which
   permissions Rycast will ask them for.

Rules that agents get wrong:

- CommonJS only (`require`, `module.exports`); `require` only `@rycast/plugin`, `@rune/*` and the
  plugin's own `./files`. No Node modules, no `fetch` (use the `Http` service).
- `plugin.toml`: `id` equals the plugin id, `contract = "0.2"`, and every permission the
  services need (`net:<exact host>` for each host).
- The calculator is data (`ctx.AddCalc`), not JavaScript: names and phrases in the calculator
  language. Check that a name is free (`calc NAME --explain`) before defining it, and use a
  `Function` and a phrase, not a `Unit`, when a conversion isn't proportional.

## Using Rycast

Hotkeys, aliases, preferences and permissions: `hotkeys_list`/`hotkeys_bind`, `aliases_set`,
`prefs_list`/`prefs_set`, `permissions_list`. Permissions a user plugin asks for are the user's to
answer; don't answer them for the user.
