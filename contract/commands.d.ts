// The types `BloodType.Run` sends and answers with: every control command (libs/control/command.blood)
// and reply (libs/control/reply.blood) as JSON. Kept by hand beside those two;
// scripts/gen-contract.py puts them in plugins/bloodtype.d.ts.
type AiBridge = "detached" | "attached";
type AiDecision = "once" | "always" | "deny";
type AiEngine = "opencode" | "claude" | "codex" | "agy";
type AiReport = { state: AiState, 
/**
 * The program it asks with (`EngineInfo.id`).
 */
engine: AiEngine, message: string | null, 
/**
 * The service's address, or where the program is, once found.
 */
service: string | null, bridge: AiBridge, chat: ChatInfo | null, 
/**
 * The model questions go to (`provider/model`), once its list is in or one was
 * picked; before that, the program's default.
 */
model: string | null, turns: Array<TurnInfo>, 
/**
 * What OpenCode is asking to do, while [`AiState::Approving`].
 */
permission: string | null, 
/**
 * The question OpenCode is asking and its options, while [`AiState::Asking`].
 */
question: string | null, 
/**
 * Chats answering in the background, or that ended there unseen (each with its `state`),
 * in the order `ai switch` visits them.
 */
background: Array<ChatInfo>, };
type AiState = "connecting" | "unavailable" | "idle" | "sending" | "answering" | "approving" | "asking" | "failed";
type WidgetReport = { id: string, title: string, plugin: string, description: string, 
/**
 * Its place from the left, 1 first; null when it doesn't show.
 */
place: number | null, updated_ms?: number, error?: string, };
type AliasInfo = { action: string, alias: string, };
type CalcReading = { 
/**
 * The reading, fully bracketed, phrases written `id(…)`.
 */
text: string, phrase_words: number, phrases: number, 
/**
 * Its value, or why it failed.
 */
result: { Ok : string } | { Err : string }, };
type CalcReport = { query: string, 
/**
 * The answer row's text (`1,628.89 usd`), or `None` when the query gets no row.
 */
answer: string | null, 
/**
 * What ↵ copies.
 */
copy: string | null, 
/**
 * "fx as of 2026-12-09" for each dated table the answer used.
 */
as_of: Array<string>, 
/**
 * Why there is no row (`nothing to do`, the first reading's error, …).
 */
silence: string | null, 
/**
 * With `explain`: the words it read, and every reading, best first.
 */
tokens: Array<string>, readings: Array<CalcReading>, 
/**
 * How long the answer took inside the app.
 */
micros: number, };
type ChatInfo = { id: string, title: string, updated_ms: number, turns: number, 
/**
 * Where a chat still answering, or one that ended in the background unseen, is; none for
 * the rest.
 */
state?: AiState, project?: string,
/**
 * The chat it is a branch of.
 */
branch_of?: string, };
type Command = { "command": "status" } | { "command": "open", query?: string, } | { "command": "hide" } | { "command": "toggle" } | { "command": "type", text: string, } | { "command": "pick", row: number, } | { "command": "filter", value: string, } | { "command": "submit" } | { "command": "back" } | { "command": "form.set", field: string, value: JsonValue, } | { "command": "panel" } | { "command": "quicklook" } | { "command": "launcher" } | { "command": "search", query: string, limit?: number, } | { "command": "calc", query: string, explain?: boolean, } | { "command": "preview", view?: string, query?: string, screens?: Array<string>, theme?: string, context?: any, } | { "command": "actions", prefix?: string, } | { "command": "run", action: string, query?: string, argument?: string, arguments?: { [key in string]?: string }, context?: any, then?: Then, } | { "command": "hotkeys.list" } | { "command": "hotkeys.bind", action: string, chord: string, } | { "command": "hotkeys.unbind", action: string, } | { "command": "hotkeys.reset", action: string, } | { "command": "aliases.list" } | { "command": "aliases.set", action: string, alias: string, } | { "command": "favorites.list" } | { "command": "favorites.add", action: string, } | { "command": "favorites.remove", action: string, } | { "command": "favorites.move", action: string, position: number, } | { "command": "usage.reset", action?: string, } | { "command": "plugins.list" } | { "command": "plugins.reload" } | { "command": "plugins.save", id: string, files: { [key in string]?: string }, } | { "command": "plugins.files", id: string, } | { "command": "plugins.uninstall", id: string, } | { "command": "plugins.disable", id: string, } | { "command": "plugins.enable", id: string, } | { "command": "plugins.log", id: string, } | { "command": "tasks.list" } | { "command": "tasks.run", id: string, data?: JsonValue, } | { "command": "tasks.switch", id: string, on: boolean, } | { "command": "prefs.list" } | { "command": "prefs.set", plugin: string, id: string, value: JsonValue, } | { "command": "permissions.list" } | { "command": "permissions.set", plugin: string, permission: string, grant: GrantChoice, } | { "command": "settings.open", tab?: string, } | { "command": "apps.rescan" } | { "command": "apps.uninstall", action: string, } | { "command": "welcome.reset" } | { "command": "window.reset" } | { "command": "diag.capture", path?: string, } | { "command": "theme.list" } | { "command": "theme.set", theme: string, } | { "command": "theme.appearance", mode: string, } | { "command": "theme.show", theme?: string, } | { "command": "theme.change", set: { [key in string]?: JsonValue }, } | { "command": "theme.reset", theme?: string, } | { "command": "theme.customize", appearance?: string, } | { "command": "login", set?: Switch, } | { "command": "hyper", key?: string, shift?: Switch, quick_press?: string, 
/**
 * Whether shortcuts draw the chord as ✦.
 */
glyph?: Switch, } | { "command": "camera.open" } | { "command": "camera.photo" } | { "command": "camera.copy" } | { "command": "camera.switch", camera?: string, } | { "command": "camera.mirror" } | { "command": "camera.close" } | { "command": "ai.open", prompt?: string, ask?: boolean, } | { "command": "ai.ask", prompt: string, bare?: boolean, } | { "command": "ai.stop", chat?: string, } | { "command": "ai.switch" } | { "command": "ai.new" } | { "command": "ai.regenerate" } | { "command": "ai.allow", decision: AiDecision, } | { "command": "ai.answer", text: string, } | { "command": "ai.dismiss" } | { "command": "ai.copy", turn?: number, } | { "command": "ai.save", turn?: number, title?: string, answer?: boolean, } | { "command": "ai.paste" } | { "command": "ai.history" } | { "command": "ai.show", chat?: string, } | { "command": "ai.resume", chat: string, } | { "command": "ai.delete", chat?: string, } | { "command": "ai.status" } | { "command": "ai.tools" } | { "command": "ai.models" } | { "command": "ai.model", model: string, } | { "command": "ai.attach", files: Array<string>, } | { "command": "ai.engines" } | { "command": "ai.engine", engine: AiEngine, } | { "command": "ai.servers" } | { "command": "ai.window", chat?: string, on_top?: Switch, } | { "command": "ai.export", chat?: string, } | { "command": "files.ask", question: string, limit?: number, } | { "command": "widgets.list" } | { "command": "widgets.set", ids: Array<string>, } | { "command": "notes.list", query?: string, } | { "command": "notes.show", name: string, form?: "markdown" | "html" | "plain", } | { "command": "notes.new", text?: string, } | { "command": "notes.open", name?: string, } | { "command": "notes.toggle" } | { "command": "notes.daily" } | { "command": "notes.pin", name: string, on: boolean, } | { "command": "notes.delete", name: string, } | { "command": "quit" };
type ErrorCode = "not-found" | "invalid" | "busy" | "conflict" | "outdated" | "timeout" | "not-running" | "failed";
type GrantChoice = "allow" | "deny" | "reset";
type HotkeyInfo = { action: string, title: string, chord: string | null, default: string | null, 
/**
 * Why the OS refused it, if it did.
 */
refused: string | null, };
type ItemInfo = { action: string, title: string, kind: string, detail: string, 
/**
 * The app's bundle or the file it opens, for items that open one.
 */
path: string | null, alias: string | null, hotkey: string | null, 
/**
 * A note (`notes.list`): when it changed, how it starts, at most 4,000 bytes, and whether it is pinned.
 */
changed_ms?: number, text?: string, pinned?: boolean, };
type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]?: JsonValue } | null;
type LauncherReport = { phase: string, picked: number, query: string, 
/**
 * The top plugin view's title, if one is pushed.
 */
view: string | null, depth: number, 
/**
 * The top view's state when it isn't a plain list: `loading`, `failed: …`, or a detail
 * view's markdown and metadata.
 */
screen: string | null, 
/**
 * The permission question showing now: "Plugin wants `net:host`: what it allows".
 */
asking: string | null, rows: Array<Row>, 
/**
 * With the action panel open: its actions (`detail` is the section, `badge` the
 * shortcut), which `pick` and `submit` choose among.
 */
actions: Array<Row>, };
type LogEntry = { 
/**
 * Unix time in milliseconds.
 */
at_ms: number, kind: LogKind, text: string, };
type LogKind = "info" | "warning" | "toast" | "notification" | "error";
/**
 * A program that can answer for Quick AI.
 */
type EngineInfo = { id: AiEngine, name: string, installed: boolean, 
/**
 * Questions go to it.
 */
picked: boolean, };
type ModelInfo = { 
/**
 * `provider/model`, as `bloodtype ai model` takes it.
 */
id: string, name: string, provider: string, 
/**
 * Questions go to it.
 */
picked: boolean, 
/**
 * OpenCode's own default.
 */
default: boolean, };
type PermissionInfo = { plugin: string, permission: string, state: PermissionState, };
type PermissionState = "allowed" | "denied" | "built-in" | "ask" | "no-prompt";
type PluginInfo = { id: string, name: string, origin: PluginOrigin, 
/**
 * Off plugins aren't loaded: they list no commands.
 */
enabled: boolean, commands: Array<string>, permissions: Array<string>, };
type PluginOrigin = "built-in" | "user";
type PluginReport = { id: string, 
/**
 * Whether the plugin is loaded now (its setup ran without throwing).
 */
loaded: boolean, 
/**
 * Why it isn't loaded, or what went wrong while loading.
 */
errors: Array<string>, 
/**
 * Calculator sets that were rejected, as `set: reason`.
 */
calc_errors: Array<string>, 
/**
 * Action ids of its commands and views (`plugin:<id>.<command>`).
 */
commands: Array<string>, calc_sets: Array<string>, fallbacks: Array<string>, 
/**
 * Background tasks, as `id: every 10s` or `id: on clipboard`.
 */
tasks: Array<string>, 
/**
 * Preferences, as `id (kind): title` (`bloodtype prefs set PLUGIN ID VALUE` sets one).
 */
prefs: Array<string>, 
/**
 * Text triggers' keywords.
 */
triggers: Array<string>, permissions: Array<string>, 
/**
 * The files written.
 */
files: Array<string>, };
type Policy = "read" | "act" | "hidden";
type PrefInfo = { plugin: string, id: string, title: string, kind: PrefType, 
/**
 * The current value; never a secret's.
 */
value: JsonValue | null, };
type PrefType = "text" | "secret" | "checkbox" | "dropdown";
type Reply = { "reply": "done", message: string, } | { "reply": "unchanged", message: string, } | { "reply": "status" } & StatusReport | { "reply": "launcher" } & LauncherReport | { "reply": "items", items: Array<ItemInfo>, micros: number, } | { "reply": "calc" } & CalcReport | { "reply": "hotkeys", hotkeys: Array<HotkeyInfo>, } | { "reply": "aliases", aliases: Array<AliasInfo>, } | { "reply": "favorites", favorites: Array<ItemInfo>, } | { "reply": "files", files: Array<{ path: string, folder: boolean }>, read: Array<string>, indexed: number, left: number, } | { "reply": "widgets", widgets: Array<WidgetReport>, } | { "reply": "themes" } & ThemesReport | { "reply": "theme" } & ThemeReport | { "reply": "plugins", plugins: Array<PluginInfo>, } | { "reply": "plugin" } & PluginReport | { "reply": "plugin-files", id: string, origin: PluginOrigin, files: { [key in string]?: string }, } | { "reply": "plugin-log", id: string, entries: Array<LogEntry>, } | { "reply": "prefs", prefs: Array<PrefInfo>, } | { "reply": "permissions", permissions: Array<PermissionInfo>, } | { "reply": "tasks", tasks: Array<TaskInfo>, } | { "reply": "ai" } & AiReport | { "reply": "chats", chats: Array<ChatInfo>, } | { "reply": "tools", tools: Array<ToolInfo>, } | { "reply": "models", models: Array<ModelInfo>, picked_default: boolean, } | { "reply": "engines", engines: Array<EngineInfo>, } | { "reply": "servers", servers: Array<ServerInfo>, error?: string, } | { "reply": "answer", text: string, } | { "reply": "preview", shots: Array<Shot>, } | { "reply": "error", code: ErrorCode, message: string, };
type Row = { 
/**
 * What picking it runs: an action id, `fallback:<plugin>.<id>`, or `view-item:<n>`.
 */
target: string, title: string, detail: string, 
/**
 * The alias or hotkey it shows.
 */
badge: string | null, };
type ServerInfo = { 
/**
 * Its name in OpenCode's config: what `@` and `ask:<name>` take.
 */
name: string, title: string, 
/**
 * `connected`, `pending`, `disabled`, `failed` or `needs_auth`.
 */
status: string, };
type Shot = { 
/**
 * What it shows: `view plugin:<id>.<view>`, `search "<query>"` or `screen <name>`.
 */
shows: string, 
/**
 * The PNG's absolute path; absent when drawing failed.
 */
image?: string, 
/**
 * Why it couldn't be drawn, or what went wrong while it was (a plugin's thrown error, a
 * view still loading when the picture was taken).
 */
problems?: Array<string>, };
type StatusReport = { version: string, protocol: number, pid: number, 
/**
 * `hidden`, `open`, `actions` or `asking`.
 */
launcher: string, items: number, plugins: number, plugin_errors: Array<string>, 
/**
 * Hotkeys the OS refused, as `action: reason`.
 */
refused_hotkeys: Array<string>, 
/**
 * Milliseconds since the app started.
 */
uptime_ms: number, };
type Switch = "on" | "off";
/** Which display the launcher opens on: the mouse's, the one with the window in front (or the mouse's without one), or the main one. */
type ShowOn = "mouse" | "window" | "main";
type TaskInfo = { 
/**
 * `plugin.id`.
 */
id: string, plugin: string, 
/**
 * When it runs, in words, one per trigger.
 */
triggers: Array<string>, on: boolean, 
/**
 * What it is doing (`waiting`, `running`), or why it is off.
 */
status: string, 
/**
 * When its last run ended, in local time.
 */
last_run?: string, 
/**
 * When it next runs on the clock, if it does.
 */
next_run?: string, 
/**
 * Why its last run failed, if it did.
 */
last_error?: string, };
type ThemeInfo = { 
/**
 * What `theme.set` takes: the file name without `.toml`, or a built-in theme's id.
 */
id: string, name: string, 
/**
 * `light` or `dark`.
 */
appearance: string, 
/**
 * A file in the themes folder (not built in).
 */
user: boolean, 
/**
 * The theme its appearance uses now.
 */
current: boolean, 
/**
 * The user changed it (`theme.change`, Settings): `theme.reset` brings back the original.
 */
changed: boolean, };
type ThemeReport = { id: string, name: string, 
/**
 * `light` or `dark`.
 */
appearance: string, 
/**
 * The theme its appearance uses now.
 */
current: boolean, 
/**
 * Every colour, style setting and text style it draws with, the user's changes included,
 * as a theme file (TOML) with a comment on each.
 */
theme: string, 
/**
 * The user's changes to it, as a theme file's tables (TOML); empty when there are none.
 */
changes: string, };
type ThemesReport = { 
/**
 * `system`, `light` or `dark`.
 */
appearance: string, 
/**
 * Where the user's theme files live.
 */
folder: string, themes: Array<ThemeInfo>, 
/**
 * Theme files that could not be read, and why.
 */
broken: Array<string>, };
type Then = { 
/**
 * What ↵ reads in the view ("Join Meeting").
 */
title: string, 
/**
 * The action id ↵ runs.
 */
action: string, 
/**
 * Data that action gets as `props.context`.
 */
context?: any, };
type ToolInfo = { name: string, policy: Policy, description: string, };
type TurnEnd = "open" | "done" | "stopped" | "failed";
type TurnInfo = { prompt: string, answer: string, 
/**
 * Tool calls, as `name (state)`.
 */
tools: Array<string>, end: TurnEnd, };
