//! The one table of commands: for each [`Command`], its CLI spelling, what it does, and who else
//! may send it. The CLI ([`crate::cli`]), Quick AI's tools ([`crate::tools`]) and plugins'
//! `Rycast.Run` ([`crate::plugins`]) are three spellings of this table, so a new command reaches
//! all three by adding its row. `cargo run -p rycast-control -- --check` keeps it whole.

use serde_json::{Map, Value};

use crate::proto::{COMMAND_NAMES, Command, Policy};

/// One argument, as Quick AI's tool schema describes it.
pub struct Param {
    pub name: &'static str,
    pub kind: ParamKind,
    pub required: bool,
    pub about: &'static str,
}

#[derive(Clone, Copy)]
pub enum ParamKind {
    Text,
    Number,
    Bool,
    /// Any JSON value (a preference's value, a plugin's files).
    Json,
}

/// One row.
pub struct Def {
    /// The wire name ([`Command::name`]).
    pub name: &'static str,
    /// The CLI spelling, for `rycast help` and `docs/cli.md`.
    pub usage: &'static str,
    /// One line on what it does: the CLI's help, and the plugin API docs.
    pub about: &'static str,
    /// Whether Quick AI is offered it as a tool.
    pub ai: Policy,
    /// Whether plugins may send it with `Rycast.Run` (act needs the `rycast` permission).
    pub plugin: Policy,
    /// What Quick AI's tool description says (`about` when empty).
    pub tool: &'static str,
    /// The tool's arguments.
    pub params: &'static [Param],
    /// CLI arguments that must parse to it (checked by `--check`).
    pub example: &'static [&'static str],
    /// JSON arguments that must deserialize to it (checked by `--check`).
    pub args: &'static str,
    /// The [`crate::proto::Reply`] variants (their `reply` tags) it answers with, besides an error.
    pub reply: &'static [&'static str],
}

const DONE: &[&str] = &["done", "unchanged"];

const fn def(name: &'static str, usage: &'static str, about: &'static str, example: &'static [&'static str]) -> Def {
    Def { name, usage, about, ai: Policy::Hidden, plugin: Policy::Hidden, tool: "", params: &[], example, args: "{}", reply: DONE }
}

impl Def {
    const fn ai(self, ai: Policy) -> Self {
        Def { ai, ..self }
    }
    const fn plugin(self, plugin: Policy) -> Self {
        Def { plugin, ..self }
    }
    /// Offered to Quick AI and plugins alike.
    const fn both(self, policy: Policy) -> Self {
        Def { ai: policy, plugin: policy, ..self }
    }
    const fn tool(self, tool: &'static str) -> Self {
        Def { tool, ..self }
    }
    const fn params(self, params: &'static [Param]) -> Self {
        Def { params, ..self }
    }
    const fn args(self, args: &'static str) -> Self {
        Def { args, ..self }
    }
    const fn reply(self, reply: &'static [&'static str]) -> Self {
        Def { reply, ..self }
    }
}

const fn p(name: &'static str, kind: ParamKind, required: bool, about: &'static str) -> Param {
    Param { name, kind, required, about }
}

use ParamKind::{Bool, Json, Number, Text};
use Policy::{Act, Hidden, Read};

pub const COMMANDS: &[Def] = &[
    def("status", "status", "what the running Rycast is doing", &["status"])
        .both(Read)
        .tool("What the running Rycast is doing: version, launcher phase, how many items are indexed, plugins and their errors.")
        .reply(&["status"]),
    // The panel's own controls drive what the user is looking at, and Quick AI is in it; a plugin
    // drives its own views with `Nav`, but may summon or close the launcher.
    def("open", "open [QUERY...]", "summon the launcher, with QUERY typed in", &["open", "term"]).plugin(Act).args(r#"{"query":"term"}"#),
    def("hide", "hide", "close the launcher", &["hide"]).plugin(Act),
    def("toggle", "toggle", "summon or close the launcher, as its hotkey does", &["toggle"]).plugin(Act),
    def("type", "type TEXT...", "replace the search field's text (launcher open)", &["type", "emoji"]).args(r#"{"text":"emoji"}"#),
    def("pick", "pick ROW", "pick row ROW (from 0) of what's showing", &["pick", "1"]).args(r#"{"row":1}"#),
    def("filter", "filter VALUE...", "pick VALUE (a value or title) in the view's search bar dropdown, as ⌘P and ↵ do", &["filter", "Fruit"]).args(r#"{"value":"Fruit"}"#),
    def("submit", "submit", "press Enter on the picked row, or submit the form showing", &["submit"]),
    def("back", "back", "press Escape: leave the view, or close the launcher", &["back"]),
    def("form.set", "form set FIELD [VALUE...]", "set a field of the form showing, as the user would; VALUE is JSON, else text (tags and files: comma-separated; dates: `tomorrow` too)", &["form", "set", "due", "tomorrow"])
        .args(r#"{"field":"due","value":"tomorrow"}"#),
    def("panel", "panel", "press ⌘K: open or close the action panel on the picked row (then pick and submit an action)", &["panel"]),
    def("quicklook", "quicklook", "press ⌘Y: Quick Look the picked row's file, or close it", &["quicklook"]),
    def("launcher", "launcher", "the launcher's phase, query, view and rows", &["launcher"]).plugin(Read).reply(&["launcher"]),
    def("search", "search QUERY... [--limit N]", "rank QUERY as one keystroke does, without opening the launcher", &["search", "term", "--limit", "5"])
        .both(Read)
        .tool("Search everything the launcher can open (apps, commands, plugin items, quicklinks, files), ranked as the launcher ranks a typed query. Each result has an `action` id to pass to `run`.")
        .params(&[p("query", Text, true, "What to search for, as a person would type it."), p("limit", Number, false, "At most this many results (default: all).")])
        .args(r#"{"query":"term","limit":5}"#)
        .reply(&["items"]),
    def("calc", "calc QUERY... [--explain]", "the calculator's answer to QUERY (root search's first row); --explain lists every reading, ranked", &["calc", "2", "+", "2", "--explain"])
        .both(Read)
        .tool("Ask Rycast's calculator, as typing in the launcher does: arithmetic, units, currency, dates and time zones, and the phrases plugins add (`20% tip on 85 usd`). `explain` lists every reading it found, best first, to see why an answer came out as it did.")
        .params(&[p("query", Text, true, "What to calculate, as a person would type it."), p("explain", Bool, false, "true to list every reading.")])
        .args(r#"{"query":"1 m to ft","explain":true}"#)
        .reply(&["calc"]),
    // Quick AI looks at what it made with it; it never touches the launcher showing.
    def("preview", "preview [screen NAME... | search QUERY... | view ACTION [QUERY...] [--context JSON]] [--theme THEME]", "draw screens, root search or a plugin view into PNG files, headless, without touching the launcher showing; prints each file", &["preview", "view", "plugin:quicklinks.search", "gh", "--theme", "luxe"])
        .ai(Read)
        .tool("Look at what the user would see, without touching the launcher on their screen: draws it headless into PNG files and answers each file's path, which you then read (open) as an image. After saving a plugin, preview each of its views (`view`) or the root search rows it adds (`query`); after a theme change, preview the screens it touches (`screens`, or nothing for search, the action panel, a detail and a form). Look for clipped or overlapping text, unreadable colours, empty or wrong rows, error screens and permission questions, fix, and preview again. Each picture takes a second or two.")
        .params(&[
            p("view", Text, false, "An action id that opens a plugin view: `plugin:<id>.<command>` (a command added with AddView), as `actions` lists them."),
            p("query", Text, false, "Text typed in root search, or with `view` in the view's search bar."),
            p("screens", Json, false, "Built-in screens to draw, by name: `open` (empty search), `search`, `calc`, `actions` (⌘K panel), `detail`, `form`, `view` (a list view), `permission`, `ai` (Quick AI), `general`, `appearance` (Settings). Left out with `view` and `query`: search, actions, detail and form."),
            p("theme", Text, false, "Draw with this theme (id or name, with the user's changes to it) instead of the one showing."),
            p("context", Json, false, "With `view`: the view's props (`props.context`)."),
        ])
        .args(r#"{"view":"plugin:quicklinks.search","query":"gh","theme":"luxe"}"#)
        .reply(&["preview"]),
    def("actions", "actions [PREFIX]", "every action id (app:, cmd:, plugin:, item:), or those starting with PREFIX", &["actions", "cmd:"])
        .both(Read)
        .tool("Every action id Rycast knows (`app:` apps, `cmd:` built-in commands, `plugin:` plugin commands, `item:` plugin items), with its title and the app or file it opens, optionally only those starting with `prefix`.")
        .params(&[p("prefix", Text, false, "Only ids starting with this, such as `cmd:` or `app:`.")])
        .args(r#"{"prefix":"cmd:"}"#)
        .reply(&["items"]),
    def(
        "run",
        "run ACTION [TEXT...] [--arg NAME=VALUE]... [--context JSON] [--query TEXT] [--then ACTION [--then-title TEXT]]",
        "run an action id, as its hotkey or row does; TEXT is what an item or command that takes text (a quicklink with {query}) runs with, --arg fills a command's argument by name, --context hands the command data, --then chains a step: the view ACTION opens offers it as its ↵ action",
        &["run", "cmd:shell.rescan-apps"],
    )
        .both(Act)
        .tool("Run an action id, exactly as picking its row in the launcher does: open an app, run a command or plugin action, open a quicklink or file. Get ids from `search` or `actions`.")
        .params(&[
            p("action", Text, true, "The action id, such as `app:Safari` or `cmd:settings.open`."),
            p("argument", Text, false, "Text for an item or command that takes some (a quicklink's {query}, a command's first argument)."),
            p("arguments", Json, false, "A plugin command's arguments, by name: `{\"city\": \"Oslo\"}`."),
            p("context", Json, false, "Data the command receives as `props.context` (a view command, as its view's props)."),
            p("query", Text, false, "The search text the item was found with, for plugins that read it."),
            p("then", Json, false, "A step after it: `{\"title\": \"Join Meeting\", \"action\": \"plugin:x.join\", \"context\": {}}`. The view the action opens shows `title` as its ↵ action; pressing it runs `action` with `context`."),
        ])
        .args(r#"{"action":"cmd:shell.rescan-apps"}"#),
    def("hotkeys.list", "hotkeys [list]", "every bound hotkey and default", &["hotkeys"]).both(Read).tool("Every hotkey: its chord, the action it runs, and its default.").reply(&["hotkeys"]),
    def("hotkeys.bind", "hotkeys bind ACTION CHORD", "bind CHORD (alt+space, cmd+shift+v) to ACTION", &["hotkeys", "bind", "cmd:settings.open", "cmd+comma"])
        .both(Act)
        .tool("Bind a global hotkey to an action id.")
        .params(&[p("action", Text, true, "The action id."), p("chord", Text, true, "Such as `alt+space` or `cmd+shift+v`.")])
        .args(r#"{"action":"cmd:settings.open","chord":"cmd+comma"}"#),
    def("hotkeys.unbind", "hotkeys unbind ACTION", "clear ACTION's hotkey", &["hotkeys", "unbind", "cmd:settings.open"])
        .both(Act)
        .tool("Clear an action's hotkey.")
        .params(&[p("action", Text, true, "The action id.")])
        .args(r#"{"action":"cmd:settings.open"}"#),
    def("hotkeys.reset", "hotkeys reset ACTION", "restore ACTION's default hotkey", &["hotkeys", "reset", "launcher.summon"])
        .both(Act)
        .tool("Restore an action's default hotkey.")
        .params(&[p("action", Text, true, "The action id.")])
        .args(r#"{"action":"launcher.summon"}"#),
    def("aliases.list", "aliases [list]", "every alias", &["aliases"]).both(Read).tool("Every alias (a short word that finds an action in the launcher).").reply(&["aliases"]),
    def("aliases.set", "aliases set ACTION ALIAS | aliases remove ACTION", "give ACTION an alias, or remove it", &["aliases", "set", "cmd:settings.open", "se"])
        .both(Act)
        .tool("Give an action an alias; an empty alias removes it.")
        .params(&[p("action", Text, true, "The action id."), p("alias", Text, true, "The alias, or empty to remove it.")])
        .args(r#"{"action":"cmd:settings.open","alias":"se"}"#),
    def("favorites.list", "favorites [list]", "the favorites, top first", &["favorites"])
        .both(Read)
        .tool("The user's favorites: the items pinned above Suggestions in the launcher, top first.")
        .reply(&["favorites"]),
    def("favorites.add", "favorites add ACTION", "pin ACTION to the end of Favorites", &["favorites", "add", "cmd:settings.open"])
        .both(Act)
        .tool("Pin an item (app, command or plugin command, by action id) to the end of the launcher's Favorites.")
        .params(&[p("action", Text, true, "The action id.")])
        .args(r#"{"action":"cmd:settings.open"}"#),
    def("favorites.remove", "favorites remove ACTION", "unpin ACTION from Favorites", &["favorites", "remove", "cmd:settings.open"])
        .both(Act)
        .tool("Remove an item from the launcher's Favorites.")
        .params(&[p("action", Text, true, "The action id.")])
        .args(r#"{"action":"cmd:settings.open"}"#),
    def("favorites.move", "favorites move ACTION POSITION", "move favorite ACTION to POSITION (1 is the top)", &["favorites", "move", "cmd:settings.open", "1"])
        .both(Act)
        .tool("Reorder the launcher's Favorites: move one to a position, 1 being the top.")
        .params(&[p("action", Text, true, "The action id."), p("position", Number, true, "1 for the top; past the end means the end.")])
        .args(r#"{"action":"cmd:settings.open","position":1}"#),
    def("usage.reset", "usage reset [ACTION]", "forget ACTION's usage history, or everything's", &["usage", "reset"])
        .both(Act)
        .tool("Forget how often an action was used (its ranking boost), or every action's.")
        .params(&[p("action", Text, false, "The action id; leave out for all.")]),
    def("plugins.list", "plugins [list]", "loaded plugins, their commands and permissions", &["plugins"])
        .both(Read)
        .tool("Loaded plugins, their commands and the permissions they hold.")
        .reply(&["plugins"]),
    def("plugins.reload", "plugins reload", "reload every plugin", &["plugins", "reload"]).both(Act).tool("Reload every plugin."),
    // Plugins never write plugins, or reach each other's settings.
    def("plugins.save", "plugins save ID DIR", "write the files under DIR as your plugin ID (replacing its folder), reload, and report what loaded; built-in ids are refused", &["plugins", "save", "my-links", "plugins/quicklinks"])
        .ai(Act)
        .tool("Create or replace one of the user's plugins: writes `files` as the whole plugin folder, reloads plugins, and reports whether it loaded, its errors (load and calculator), and the commands, calculator sets and fallbacks it added. Built-in plugin ids are refused: make a new plugin instead. Load the `rycast` skill first.")
        .params(&[
            p("id", Text, true, "The plugin id: lowercase kebab-case, equal to `id` in plugin.toml."),
            p("files", Json, true, "Every file of the plugin, as an object from path in the folder (`plugin.toml`, `init.js`, `lib/table.js`) to its text. Replaces the folder: include unchanged files too."),
        ])
        .args(r#"{"id":"kitchen","files":{"plugin.toml":"id = \"kitchen\"","init.js":""}}"#)
        .reply(&["plugin"]),
    def("plugins.files", "plugins files ID", "a plugin's source files, built-in or yours", &["plugins", "files", "units"])
        .both(Read)
        .tool("A plugin's source files (built-in or the user's), to read before changing a user plugin or as examples.")
        .params(&[p("id", Text, true, "The plugin id.")])
        .args(r#"{"id":"units"}"#)
        .reply(&["plugin-files"]),
    def("plugins.uninstall", "plugins uninstall ID", "uninstall your plugin ID: its folder, saved data, preferences and permissions; built-in plugins can't be uninstalled", &["plugins", "uninstall", "my-plugin"])
        .ai(Act)
        .tool("Uninstall one of the user's plugins: deletes its folder, its saved data, preferences and permission answers, and reloads. Built-in plugins can't be uninstalled (disable them instead). Only when the user asks for it.")
        .params(&[p("id", Text, true, "The plugin id.")])
        .args(r#"{"id":"kitchen"}"#),
    def("plugins.disable", "plugins disable ID", "turn plugin ID off (built-in or yours): its commands, items, tasks and calculator sets go until it's enabled", &["plugins", "disable", "emoji"])
        .ai(Act)
        .tool("Turn a plugin off (built-in or the user's): it stops loading, so its commands, items, background tasks and calculator sets disappear until it is enabled again. Its files and data stay.")
        .params(&[p("id", Text, true, "The plugin id.")])
        .args(r#"{"id":"emoji"}"#),
    def("plugins.enable", "plugins enable ID", "turn a disabled plugin back on", &["plugins", "enable", "emoji"])
        .ai(Act)
        .tool("Turn a disabled plugin back on.")
        .params(&[p("id", Text, true, "The plugin id.")])
        .args(r#"{"id":"emoji"}"#),
    def("plugins.log", "plugins log ID", "what plugin ID logged, toasted and threw lately (each save clears it)", &["plugins", "log", "my-plugin"])
        .both(Read)
        .tool("What a plugin logged (Log.Info/Warn), toasted and threw lately, oldest first; each plugins_save clears it. Read it after `run` to see what a command did or why it failed.")
        .params(&[p("id", Text, true, "The plugin id.")])
        .args(r#"{"id":"my-plugin"}"#)
        .reply(&["plugin-log"]),
    def("tasks.list", "tasks [list]", "every plugin's background tasks: when each runs, whether it is on, its last and next run and last error", &["tasks"])
        .both(Read)
        .tool("Every plugin's background tasks (`AddBackgroundTask`): when each runs, whether it is on (or why it is off), when it last ran and next runs, and its last error.")
        .reply(&["tasks"]),
    def("tasks.run", "tasks run ID [JSON]", "run background task ID (`plugin.task`) now; its event is `{ on: \"manual\", data: JSON }`", &["tasks", "run", "my-plugin.refresh"])
        .both(Act)
        .tool("Run a background task now, to try it or to push an event in from outside. Its `run` gets `{ on: \"manual\", data }`. Read `plugins_log` after to see what it did.")
        .params(&[p("id", Text, true, "The task: `plugin.task`, as `tasks_list` names it."), p("data", Json, false, "Any JSON for the run's `event.data`.")])
        .args(r#"{"id":"my-plugin.refresh","data":{"status":"failed"}}"#),
    def("tasks.switch", "tasks on|off ID", "switch background task ID on or off", &["tasks", "off", "my-plugin.refresh"])
        .ai(Act)
        .tool("Switch a background task on or off (a task that kept failing switches itself off).")
        .params(&[p("id", Text, true, "The task: `plugin.task`."), p("on", Bool, true, "On (true) or off (false).")])
        .args(r#"{"id":"my-plugin.refresh","on":false}"#),
    def("prefs.list", "prefs [list]", "every plugin preference and its value (never a secret's)", &["prefs"])
        .ai(Read)
        .tool("Every plugin preference and its value (secrets are never shown).")
        .reply(&["prefs"]),
    def("prefs.set", "prefs set PLUGIN ID VALUE", "set a preference; VALUE is JSON, else text", &["prefs", "set", "clipboard-history", "limit", "200"])
        .ai(Act)
        .tool("Set a plugin preference. Secrets can't be set this way.")
        .params(&[p("plugin", Text, true, "The plugin id."), p("id", Text, true, "The preference id."), p("value", Json, true, "The new value (text, number, true/false).")])
        .args(r#"{"plugin":"clipboard-history","id":"limit","value":200}"#),
    def("permissions.list", "permissions [list]", "every plugin permission and its answer", &["permissions"])
        .both(Read)
        .tool("Every plugin permission and whether the user allowed it.")
        .reply(&["permissions"]),
    // Answering plugin permissions is the user's call, in Settings.
    def("permissions.set", "permissions allow|deny|reset PLUGIN PERMISSION", "answer a plugin permission, or forget the answer", &["permissions", "reset", "my-plugin", "clipboard"])
        .args(r#"{"plugin":"my-plugin","permission":"clipboard.read","grant":"reset"}"#),
    def("settings.open", "settings [TAB]", "open Settings (general, appearance, hotkeys, extensions, aliases)", &["settings", "hotkeys"])
        .both(Act)
        .tool("Open Rycast's Settings window, optionally on a tab.")
        .params(&[p("tab", Text, false, "`general`, `hotkeys`, `extensions` or `aliases`.")])
        .args(r#"{"tab":"hotkeys"}"#),
    def("welcome.reset", "welcome reset", "show the first-run welcome card again", &["welcome", "reset"]),
    def("window.reset", "window reset", "put the launcher back at its default spot (forget where it was dragged)", &["window", "reset"])
        .both(Act)
        .tool("Move Rycast's launcher window back to its default spot on every display, forgetting where it was dragged."),
    def("diag.capture", "diag capture [PATH]", "save a diagnostic capture (.runecap) of the launcher's last 30 s on screen, without text; opens the launcher", &["diag", "capture"]),
    def("apps.rescan", "apps rescan", "rescan installed applications", &["apps", "rescan"]).both(Act).tool("Rescan installed applications."),
    def("theme.list", "theme [list]", "the appearance (system, light, dark), the theme each uses, and every theme", &["theme"])
        .both(Read)
        .tool("Rycast's appearance (follow the system, or always light or dark), the theme each appearance uses, every theme (built in, and the user's files in the themes folder) and theme files that failed to read.")
        .reply(&["themes"]),
    def("theme.set", "theme set THEME...", "use THEME (an id or name) for its appearance", &["theme", "set", "midnight"])
        .both(Act)
        .tool("Use a theme for its appearance (light or dark). With a fixed appearance, switch to the theme's.")
        .params(&[p("theme", Text, true, "The theme's id or name, from `theme.list`.")])
        .args(r#"{"theme":"midnight"}"#),
    def("theme.appearance", "theme appearance system|light|dark", "follow the system's appearance, or always show light or dark", &["theme", "appearance", "dark"])
        .both(Act)
        .tool("Follow the system's light or dark appearance (`system`), or always show `light` or `dark`.")
        .params(&[p("mode", Text, true, "`system`, `light` or `dark`.")])
        .args(r#"{"mode":"dark"}"#),
    def("theme.show", "theme show [THEME...]", "a theme as it draws (the one showing when left out): every colour, style setting and text style, and your changes to it", &["theme", "show", "luxe"])
        .both(Read)
        .tool("A theme as it draws now (the one showing when `theme` is left out): every colour token, style setting and text style with what each is for, as a TOML theme file, and the user's changes to it. Read it before `theme_change`: people name colours by what they see (\"the green\"), so find the tokens whose values are that colour.")
        .params(&[p("theme", Text, false, "The theme's id or name, from `theme.list`.")])
        .args(r#"{"theme":"luxe"}"#)
        .reply(&["theme"]),
    def("theme.change", "theme change KEY VALUE [KEY VALUE...]", "change only what KEY names in the theme showing (a colour like accent, a style setting like row_height, a text style like row); VALUE is JSON, else text", &["theme", "change", "accent", "#ff69b4"])
        .both(Act)
        .tool("Change only what the user asks for in the theme showing, keeping everything else about it (on Luxe, \"make the green pink\" stays Luxe with pink). Changes add to earlier ones and are kept until `theme_reset`. Never write theme files for this.")
        .params(&[p(
            "set",
            Json,
            true,
            "An object of keys to new values: a colour token to sRGB hex (`{\"accent\": \"#ff69b4\", \"selection\": \"#ff69b433\"}`), a style setting to its value (`{\"row_height\": 44}`), a text style to the parts that change (`{\"row\": {\"size\": 15}}`). Keys as `theme_show` lists them; `colors.`, `style.` or `type.` in front is optional.",
        )])
        .args(r##"{"set":{"accent":"#ff69b4","row":{"size":15}}}"##),
    def("theme.reset", "theme reset [THEME...]", "drop every change to a theme (the one showing when left out), so it looks as it comes", &["theme", "reset", "luxe"])
        .both(Act)
        .tool("Put a theme back as it comes (the one showing when `theme` is left out), dropping every change the user made to it.")
        .params(&[p("theme", Text, false, "The theme's id or name, from `theme.list`.")])
        .args(r#"{"theme":"luxe"}"#),
    def("theme.customize", "theme customize [light|dark]", "copy the theme in use into the themes folder as a file to edit (every colour token), and use it", &["theme", "customize"])
        .plugin(Act)
        .args(r#"{"appearance":"dark"}"#),
    def("login", "login [on|off]", "whether Rycast launches at login (macOS: Rycast.app only), or turn it on or off", &["login", "on"]).plugin(Act).args(r#"{"set":"on"}"#),
    def("hyper", "hyper [<key>|off] | hyper shift on|off | hyper quick-press nothing|escape|caps-lock | hyper glyph on|off", "the Hyper Key: hold one key (caps-lock, or left-/right- control, shift, option, command) for ⌃⌥⇧⌘; or turn it off, leave Shift out, set what a quick Caps Lock press does, or whether shortcuts show the chord as ✦", &["hyper", "caps-lock"]).args(r#"{"key":"caps-lock"}"#),
    def("camera.open", "camera [open]", "show the camera's live preview", &["camera"]).plugin(Act),
    def("camera.photo", "camera photo", "take a photo into Pictures", &["camera", "photo"]).plugin(Act),
    def("camera.copy", "camera copy", "take a photo onto the clipboard", &["camera", "copy"]).plugin(Act),
    def("camera.switch", "camera switch [CAMERA...]", "switch to CAMERA (a name or id, as ⌘K's Switch Camera… lists them), or to the next camera", &["camera", "switch", "FaceTime", "HD", "Camera"])
        .plugin(Act)
        .args(r#"{"camera":"FaceTime HD Camera"}"#),
    def("camera.mirror", "camera mirror", "flip the preview and photos left to right", &["camera", "mirror"]).plugin(Act),
    def("camera.close", "camera close", "leave the camera preview", &["camera", "close"]).plugin(Act),
    // Quick AI is the one asking for tools: its own controls aren't tools.
    def("ai.open", "ai [open [TEXT...] [--ask]]", "show Quick AI; with TEXT, ask it in a new chat (--ask), or leave it typed in", &["ai", "open", "what", "is", "rycast", "--ask"])
        .plugin(Act)
        .args(r#"{"prompt":"Explain this","ask":true}"#),
    def("ai.ask", "ai ask TEXT...", "ask TEXT in a session of its own that never shows, and print the whole answer once it's done", &["ai", "ask", "what", "time", "is", "it"])
        .plugin(Act)
        .args(r#"{"prompt":"Fix the grammar: me and him goes"}"#)
        .reply(&["answer"]),
    def("ai.stop", "ai stop [CHAT]", "stop the answer coming in: the chat showing's, or CHAT's (showing or running in the background)", &["ai", "stop"]).plugin(Act),
    def("ai.switch", "ai switch", "show the chat running in the background that most needs a look (⌘J): one waiting on you, then one that ended, then the one running longest", &["ai", "switch"]).plugin(Act),
    def("ai.new", "ai new", "start a new, empty chat", &["ai", "new"]).plugin(Act),
    def("ai.regenerate", "ai regenerate", "ask the last question again", &["ai", "regenerate"]).plugin(Act),
    // OpenCode's permission requests are the user's to answer.
    def("ai.allow", "ai allow once|always|deny", "answer OpenCode's permission request", &["ai", "allow", "once"]).args(r#"{"decision":"once"}"#),
    // So are its questions (the `question` tool, an MCP server's form).
    def("ai.answer", "ai answer TEXT...", "answer the question OpenCode is asking: an option's label (comma separated for several) or your own words", &["ai", "answer", "Blue"]).args(r#"{"text":"Blue"}"#),
    def("ai.dismiss", "ai dismiss", "close the question OpenCode is asking without answering it", &["ai", "dismiss"]),
    def("ai.copy", "ai copy [N]", "copy answer N (from 1), or the last answer", &["ai", "copy", "2"]).plugin(Act),
    def("ai.paste", "ai paste", "paste the last answer into the app in front", &["ai", "paste"]).plugin(Act),
    def("ai.history", "ai history", "every chat, newest first", &["ai", "history"]).plugin(Read).reply(&["chats"]),
    def("ai.show", "ai show [CHAT]", "a chat's transcript (the current one without CHAT)", &["ai", "show"]).plugin(Read).reply(&["ai"]),
    def("ai.resume", "ai resume CHAT", "make CHAT the current chat, and show it", &["ai", "resume", "c1"]).plugin(Act).args(r#"{"chat":"c1"}"#),
    def("ai.delete", "ai delete CHAT|all", "delete a chat, or every chat", &["ai", "delete", "all"]).plugin(Act),
    def("ai.status", "ai status", "the OpenCode service, the tool bridge and the current chat", &["ai", "status"]).plugin(Read).reply(&["ai"]),
    def("ai.tools", "ai tools", "the tools Quick AI offers OpenCode", &["ai", "tools"]).plugin(Read).reply(&["tools"]),
    def("ai.models", "ai models", "the models OpenCode offers Quick AI, the one it asks with marked", &["ai", "models"]).plugin(Read).reply(&["models"]),
    def("ai.model", "ai model MODEL|default", "ask with MODEL (provider/model, its id or its name) from the next question on; default follows OpenCode's", &["ai", "model", "anthropic/claude-sonnet-4-5"])
        .plugin(Act)
        .args(r#"{"model":"anthropic/claude-sonnet-4-5"}"#),
    def("ai.attach", "ai attach FILE...", "show Quick AI with FILEs in the composer, sent with the next question (pictures show as thumbnails), as ⌘V of files copied in Finder does", &["ai", "attach", "/tmp/shot.png"])
        .plugin(Act)
        .args(r#"{"files":["/tmp/shot.png"]}"#),
    def("ai.servers", "ai servers", "the MCP servers set up in OpenCode, which @NAME in root search and the \"Ask NAME\" commands (run ask:NAME) ask Quick AI with", &["ai", "servers"]).plugin(Read).reply(&["servers"]),
    def("ai.save", "ai save [N] [TITLE...]", "save the Code Mode program answer N ran (the last one that ran one) as a command called TITLE that reruns it with no model", &["ai", "save", "My", "open", "issues"]).args(r#"{"title":"My open issues"}"#),
    def("quit", "quit", "quit Rycast", &["quit"]),
];

/// The row for `name`.
pub fn def_of(name: &str) -> Option<&'static Def> {
    COMMANDS.iter().find(|d| d.name == name)
}

/// The command `name` with JSON `args` (an object, or nothing).
pub fn command(name: &str, args: &Value) -> Result<Command, String> {
    let mut object = match args {
        Value::Object(map) => map.clone(),
        Value::Null => Map::new(),
        _ => return Err("arguments must be an object".into()),
    };
    object.insert("command".into(), Value::String(name.to_owned()));
    serde_json::from_value(Value::Object(object)).map_err(|e| format!("bad arguments for {name}: {e}"))
}

/// Checks [`COMMANDS`] against the protocol: every command has exactly one row, and every row's
/// JSON example deserializes to its own command. Returns the problems.
pub fn check() -> Vec<String> {
    let mut problems = Vec::new();
    for name in COMMAND_NAMES {
        match COMMANDS.iter().filter(|d| d.name == *name).count() {
            1 => {}
            0 => problems.push(format!("command `{name}` has no row in table::COMMANDS")),
            _ => problems.push(format!("command `{name}` has more than one row in table::COMMANDS")),
        }
    }
    for d in COMMANDS {
        if !COMMAND_NAMES.contains(&d.name) {
            problems.push(format!("table::COMMANDS has a row for `{}`, which isn't a command", d.name));
        }
        let args: Value = serde_json::from_str(d.args).unwrap_or(Value::Null);
        match command(d.name, &args) {
            Ok(c) if c.name() == d.name => {}
            Ok(c) => problems.push(format!("`{}`'s JSON example is `{}`", d.name, c.name())),
            Err(e) => problems.push(format!("`{}`'s JSON example: {e}", d.name)),
        }
        if d.ai == Hidden && !(d.params.is_empty() && d.tool.is_empty()) {
            problems.push(format!("`{}` describes a tool but isn't one", d.name));
        }
        if d.ai != Hidden && d.tool.is_empty() {
            problems.push(format!("`{}` is a tool without a description for Quick AI (`.tool(…)`)", d.name));
        }
    }
    problems
}
