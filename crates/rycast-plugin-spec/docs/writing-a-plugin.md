# Writing a plugin

A Rycast plugin is a folder with a `plugin.toml` and CommonJS JavaScript. It runs on
[Psychoscript](https://github.com/anomalyco/psychoscript), a sandboxed JavaScript interpreter, inside
the launcher. Nothing is built or installed: Rycast reads the folder. The full API is in the
[reference](api.md); the calculator's language is in [calculator.md](../../../docs/calculator.md).

This guide is exact on purpose: plugins are mostly written by coding agents.

```mermaid
flowchart LR
  subgraph Folder["&lt;id&gt;/"]
    TOML["plugin.toml"]
    INIT["init.js (entry)"]
    MOD["other .js modules"]
  end
  INIT -->|"ctx.Add* (data + callbacks)"| HOST["Rycast: root search, views,<br/>calculator, background tasks"]
  INIT -->|"ctx.GetService"| SVC["services: Clipboard, Http,<br/>Store, Toast, Open…"]
  INIT -->|"require('./…')"| MOD
```

## Where plugins live

| | Where | Who changes it |
|---|---|---|
| Built-in plugins (`units`, `dates`, `quicklinks`, `snippets`, …) | inside Rycast | nobody: they are read-only. Read them as examples. |
| Your plugins | `<config>/rycast/plugins/<id>/` (macOS: `~/Library/Application Support/rycast/plugins`, Linux: `~/.config/rycast/plugins`) | you, through `plugin_save` |

A user plugin can't take a built-in plugin's id, and can't redefine a calculator name a built-in
plugin owns. To extend a built-in plugin, make a new plugin that builds on its names (a calculator
set may use names from any other set).

## The loop

| Step | Quick AI tool | CLI |
|---|---|---|
| Read an existing plugin (yours to change it, a built-in one as an example) | `plugin_files({id})` | `rycast plugins files ID` |
| Save the whole plugin; it reloads and reports | `plugin_save({id, files})` | `rycast plugins save ID DIR` |
| Try a calculator query | `calc({query, explain})` | `rycast calc QUERY [--explain]` |
| Find what root search shows for a query | `search({query})` | `rycast search QUERY` |
| Run a command or item | `run({action})` | `rycast run ACTION` |
| Delete one of your plugins | `plugin_delete({id})` | `rycast plugins delete ID` |

`plugin_save` replaces the plugin's whole folder with the files you pass, so always pass every file.
Its answer says whether the plugin loaded, its load errors, its rejected calculator sets with the
reason, and the commands (`plugin:<id>.<command>`), calculator sets and fallbacks it added. Read
it after every save: a plugin that saved is not a plugin that works.

## 1. plugin.toml

```toml
id = "kitchen"
name = "Kitchen"
version = "0.1.0"
contract = "0.2"
description = "Cooking units and a timer."
permissions = ["clipboard.write"]
```

- `id`: lowercase kebab-case, the same as the folder name and the id you save under.
- `contract`: `"0.2"`, exactly.
- `entry` (optional) defaults to `init.js`.
- `permissions`: every permission the services you use need (the [Permissions table](api.md#permissions)).
  A service whose permission isn't listed is `undefined` from `GetService`. `net:<host>` names each
  host exactly (`net:hacker-news.firebaseio.com`). Prompting permissions ask the user the first
  time they're used; you can't answer for the user.

## 2. init.js

```js
const plugin = require("@rycast/plugin");

module.exports = plugin.defineLauncher((ctx) => {
    const Clipboard = ctx.GetService("Clipboard");
    const Toast = ctx.GetService("Toast");

    ctx.AddCommand({
        id: "copy-date",
        title: "Copy Today's Date",
        icon: "📅",
        keywords: ["date", "today"],
        async run() {
            await Clipboard.WriteText(new Date().toISOString().slice(0, 10));
            Toast.Show("Copied");
            return { close: true };
        },
    });
});
```

- CommonJS only: `require` and `module.exports`. Never `import` or `export`.
- `require` takes only `@rycast/plugin`, `@rune/<module>`, and the plugin's own files (`./table`
  or `@self/table`). There is no npm, no Node API (`fs`, `path`, `process`), and no `fetch`: the
  network is `Http.Fetch`.
- Standard JavaScript works: `Date`, `JSON`, `Math`, `Promise`, `async`/`await`, `setTimeout`,
  `setInterval`, `crypto.randomUUID()`.
- Each call into the plugin gets 250 ms of CPU. Long work goes in a background task or is
  split up.
- The setup function runs once per load. Module-level variables live until the plugin reloads
  (every save reloads all plugins); anything that must survive goes in `Store`.

## 3. Which contribution

| You want | Use | Notes |
|---|---|---|
| Something to do from root search | `AddCommand` | `run` may return a [Nav](api.md#nav) (`{close: true}`, `{push: "view-id"}`) |
| A screen: list, grid, detail or form | `AddView` | also adds a root-search command unless `hidden: true`; open a hidden view with `{push: id, props}` |
| Many searchable rows in root search (bookmarks, emoji) | `AddItems` | data only, ranked by Rycast; `run(itemId, argument)` when picked |
| A row for any typed text ("Search X for …") | `AddFallback` | `{query}` in the title |
| Typed math, units, conversions, dates | `AddCalc` | pure data, no JavaScript per keystroke: read [calculator.md](../../../docs/calculator.md) |
| Work on a timer or on each clipboard copy | `AddBackgroundTask` | `interval` in seconds, 10 at least |
| A setting the user fills in | `AddPreference` | read with `Preferences.Get(id)` (secrets: `GetSecret`) |
| Expand a typed keyword anywhere | `AddTextTrigger` | needs `text.expand` |

No plugin JavaScript runs while the user types in root search: commands, items and calculator sets
are handed over as data first. Only a view with `searchable: true` gets `onSearch` calls.

## 4. Views

`render(props, query)` returns [ViewData](api.md#viewdata). Rycast filters list and grid rows as the
user types. Actions: each row's `actions`, then the view's own; the first runs on ↵, the rest are
in ⌘K. `onAction(actionId, itemId, props)` handles them; `onSubmit(values, props)` handles a form.
Return `{reload: true}` to call `render` again after changing data, `{pop: true}` to go back.

`render` may be `async` (fetch, then return the rows). Return an error row rather than throwing when
a fetch fails.

## 5. State

`Store.Get(key)` / `Store.Set(key, value)` keep JSON-like values per plugin, on disk. Read them in
`render` and `run`, not once at setup, so two commands of one plugin see each other's changes.

## 6. Mistakes agents make

- Writing a Claude Code, OpenCode or VS Code plugin. A Rycast plugin is only the folder above.
- Editing a built-in plugin, or reusing its id. Make your own plugin.
- Forgetting a permission in `plugin.toml` (the service is then `undefined` and the call throws).
- ESM `import`/`export`, Node modules, or `fetch`.
- Saving only the changed file: `plugin_save` replaces the folder.
- Calculator: redefining a name another set owns (`mph`, `kph`? check with `calc --explain`
  first), using a `Unit` where the conversion isn't proportional (use a `Function` and a phrase),
  writing `5 / 9 K` instead of `5 K / 9`.
- Reporting success without trying it: run the command or the calculator queries after saving.
