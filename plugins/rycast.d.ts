// Rycast plugin contract 0.2: TypeScript ambient declarations for Psychoscript JS plugins.
// Generated from crates/rycast-plugin-spec/contract.json by `cargo run -p rycast-plugin-spec -- --write`. Do not edit.
// Type-check plugins with `tsc --noEmit -p plugins/tsconfig.json`.

/** A command the launcher lists and runs. */
interface CommandSpec {
    /** Unique within the plugin. Its action id is `plugin:<plugin id>.<id>` (hotkeys bind to it). */
    id: string;
    /** What the launcher lists. */
    title: string;
    /** A quiet detail beside the title. */
    subtitle?: string;
    /** Extra words the search field matches. */
    keywords?: string[];
    /** A short glyph (an emoji or symbol) drawn as the row's icon. */
    icon?: string;
    /** A suggested global chord (`cmd+shift+e`). Never bound until the user accepts it in Settings. */
    hotkey?: string;
    /** Runs when the command is picked. Return a `Nav` to open a view. */
    run: () => void | Nav | Promise<void | Nav>;
}

/** What a command or action asks the launcher to do next. */
interface Nav {
    /** Opens the plugin's view with this id on top of the back stack. */
    push?: string;
    /** Passed to the pushed view's `render`. */
    props?: any;
    /** Goes back one view. */
    pop?: boolean;
    /** Hides the launcher. */
    close?: boolean;
    /** Calls the current view's `render` again. */
    reload?: boolean;
}

/** One row of data the host ranks with the launcher's own search. */
interface ItemSpec {
    /** Unique within its group. */
    id: string;
    /** What the row shows. */
    title: string;
    /** A quiet detail. */
    subtitle?: string;
    /** Words that find it without ranking it. */
    keywords?: string[];
    /** A short glyph drawn as the row's icon. */
    icon?: string;
    /** The row takes typed text, and this names it (`Query`). Typing one of its keywords (or its alias), a space and the text offers the row first, and picking it passes the text to `run`. */
    argument?: string;
}

/** A group of rows for root search: every emoji, every quicklink. Adding a group with an id already used replaces it. */
interface ItemsSpec {
    /** The group's id. */
    id: string;
    /** The rows. No JavaScript runs while the user types: the host ranks these. */
    items: ItemSpec[];
    /** Runs when one of the rows is picked, with the typed text when the row takes an `argument` (`undefined` when it was picked without one). */
    run: (itemId: string, argument?: string) => void | Nav | Promise<void | Nav>;
}

/** One set of calculator names and phrases (docs/calculator.md). Pure data: no JavaScript runs while the user types. Adding a set with an id this plugin already used replaces the whole set (how a rate table refreshes). A set that doesn't load (a name another set defines, a body that doesn't parse) is rejected whole and logged; the last good copy stays. */
interface CalcSetSpec {
    /** The set's id, unique within the plugin. */
    id: string;
    /** When the set's data was true (`"2026-12-09"`). Answers that used the set show `<id> as of <asOf>`. */
    asOf?: string;
    /** Words bound to definitions. A name another set already defines rejects this set. */
    names?: CalcName[];
    /** Word patterns rewritten to expressions. */
    phrases?: CalcPhrase[];
}

/** A word bound to one definition. `kind` says which other fields it takes; a field that doesn't go with the kind rejects the set. */
interface CalcName {
    /** The word as typed (`ft`, `usd`, `tip`). Matched exactly first, then ignoring case when only one name fits. */
    name: string;
    /** Other spellings of the same name (`feet`, `foot`). */
    aliases?: string[];
    /** BaseUnit starts a new dimension (takes `dimension`, `prefixes`, `decimals`). Unit is defined by an expression and can follow a number and `to` (takes `value`, `prefixes`, `zero`, `decimals`). Value is anything else, like a constant or zone, and can't follow `to` (takes `value`). Function is written in the calculator language (takes `params`, `body`). */
    kind: "BaseUnit" | "Unit" | "Value" | "Function";
    /** BaseUnit: the new dimension's name (`money`). Two base units of one dimension reject the set. */
    dimension?: string;
    /** Unit or Value: an expression in the calculator language (`"12 in"`, `"1.0842 usd"`). A Unit's value must be a nonzero quantity or period. */
    value?: string;
    /** Unit: where zero of this unit sits, for offset scales (`"273.15 K"` for °C). `n <unit>` is then absolute, and `to <unit>` subtracts it. */
    zero?: string;
    /** BaseUnit or Unit: makes prefixed names (`Si`: km, mg…; `Binary`: KiB, MiB… plus Si). A name written out by any set wins over a made one. Default `None`. */
    prefixes?: "None" | "Si" | "Binary";
    /** BaseUnit: decimals shown for an answer in exactly this dimension (2 for money). Unit: decimals shown for an answer in exactly this unit, over its dimension's (8 for `btc`). */
    decimals?: number;
    /** Function: its parameters, in call order. */
    params?: CalcParam[];
    /** Function: an expression in the calculator language; the params are names in it. */
    body?: string;
}

/** A function parameter. A call whose argument has another type fails. */
interface CalcParam {
    /** The name the body uses. */
    name: string;
    /** What it accepts. Number is a quantity with no unit. Default `Any`. */
    type?: "Any" | "Number" | "Quantity" | "Moment" | "Period" | "Zone" | "Bool" | "Text" | "List" | "Function";
}

/** A word pattern with typed holes, rewritten to an expression. When several readings answer, the one using the most phrase words wins, then the fewest phrases, then the first found. */
interface CalcPhrase {
    /** Words and symbols with holes written `{name:Type}` (`{p:Number} % tip on {x:Any}`). Needs at least one word. Hole types are those of CalcParam; a reading whose hole value has another type is dropped. */
    pattern: string;
    /** The expression the phrase means, in the calculator language; the holes are names in it (`x * p / 100`). */
    body: string;
}

/** An action in a view's action panel (⌘K). The first one runs on Enter. */
interface ActionSpec {
    /** Passed to the view's `onAction`. */
    id: string;
    /** What the panel lists. */
    title: string;
    /** A chord shown beside it and handled while the view is open (`cmd+c`). */
    shortcut?: string;
    /** Destructive actions draw in red. */
    style?: "default" | "destructive";
}

/** A row (or grid cell) in a list or grid view. */
interface ViewItem {
    /** Unique within the view. */
    id: string;
    /** The row's title. */
    title: string;
    /** A quiet detail. */
    subtitle?: string;
    /** Words the view's search field also matches. */
    keywords?: string[];
    /** A glyph: drawn large in a grid, beside the title in a list. */
    icon?: string;
    /** Right-aligned text (a date, a count). */
    accessory?: string;
    /** Markdown shown in a side panel while the row is selected (list views). */
    detail?: string;
    /** This row's actions; the view's own follow them. */
    actions?: ActionSpec[];
}

/** A field in a form view. */
interface FormField {
    /** The key in the values `onSubmit` receives. */
    id: string;
    /** The field's label. */
    title: string;
    /** The kind of control. */
    type: "text" | "textarea" | "password" | "checkbox" | "dropdown";
    /** Shown while empty. */
    placeholder?: string;
    /** The starting value. */
    value?: string | boolean;
    /** A dropdown's choices. */
    options?: string[];
}

/** What a view's `render` returns: data the host draws. The host filters list and grid rows as the user types. */
interface ViewData {
    /** How to draw it. */
    kind: "list" | "grid" | "detail" | "form";
    /** Shown in the search bar's place for detail and form views. */
    title?: string;
    /** The search field's placeholder (list, grid). */
    placeholder?: string;
    /** Rows (list) or cells (grid). */
    items?: ViewItem[];
    /** Grid columns (default 6). */
    columns?: number;
    /** A detail view's body. */
    markdown?: string;
    /** A detail view's label and value pairs. */
    metadata?: [string, string][];
    /** A form's fields. */
    fields?: FormField[];
    /** The view's own actions. */
    actions?: ActionSpec[];
    /** When true, the host calls `onSearch` (debounced) instead of filtering rows itself: for remote search. */
    searchable?: boolean;
}

/** A screen the host draws from data, with an action panel and a back stack. */
interface ViewSpec {
    /** Unique within the plugin. */
    id: string;
    /** Also the root-search command that opens it, unless `hidden`. */
    title: string;
    /** The command's detail. */
    subtitle?: string;
    /** The command's keywords. */
    keywords?: string[];
    /** The command's glyph. */
    icon?: string;
    /** A suggested global chord for the command that opens it. Never bound until the user accepts it in Settings. */
    hotkey?: string;
    /** Reachable only by `{ push: id }`, not from root search. */
    hidden?: boolean;
    /** Builds the view's data. */
    render: (props: any, query: string) => ViewData | Promise<ViewData>;
    /** Runs a picked action. */
    onAction?: (actionId: string, itemId: string | null, props: any) => void | Nav | Promise<void | Nav>;
    /** A form's submit. */
    onSubmit?: (values: Record<string, string | boolean>, props: any) => void | Nav | Promise<void | Nav>;
    /** For `searchable` views: called 200 ms after typing pauses. */
    onSearch?: (query: string, props: any) => ViewData | Promise<ViewData>;
}

/** A row shown under the results (and alone when nothing matches): "Search the web for …". */
interface FallbackSpec {
    /** Unique within the plugin. */
    id: string;
    /** `{query}` is replaced with what was typed. */
    title: string;
    /** A glyph. */
    icon?: string;
    /** Runs with the typed text. */
    run: (query: string) => void | Nav | Promise<void | Nav>;
}

/** JavaScript the host runs on a schedule or on a host event. The host enforces a minimum interval of 10 seconds. */
interface BackgroundTaskSpec {
    /** Unique within the plugin. */
    id: string;
    /** Seconds between runs. */
    interval?: number;
    /** Runs on each clipboard change instead (needs `clipboard.read`), with the copied text. Password managers' entries never arrive. */
    on?: "clipboard";
    /** The work. */
    run: (event?: string) => void | Promise<void>;
}

/** A keyword the host's key monitor expands wherever the user types (needs `text.expand`). The plugin never sees keystrokes. */
interface TextTriggerSpec {
    /** Typed anywhere, it is replaced (at most 64 characters). */
    keyword: string;
    /** The replacement. */
    text?: string;
    /** Computes the replacement instead (a date, say). */
    expand?: () => string | Promise<string>;
}

/** Names a text trigger to withdraw. */
interface TextTriggerRef {
    /** The keyword `AddTextTrigger` added. */
    keyword: string;
}

/** A setting the host shows in Settings → Extensions. Secret ones go to the system keychain. */
interface PreferenceSpec {
    /** Read with `Preferences.Get(id)`. */
    id: string;
    /** The label. */
    title: string;
    /** The kind of control. */
    type: "text" | "secret" | "checkbox" | "dropdown";
    /** One line under the label. */
    description?: string;
    /** The value before the user sets one. */
    default?: string | boolean;
    /** A dropdown's choices. */
    options?: string[];
}

/** An HTTP request's options. */
interface HttpInit {
    /** GET by default. */
    method?: string;
    /** Request headers. */
    headers?: Record<string, string>;
    /** The request body. */
    body?: string;
}

/** An HTTP response (any status). */
interface HttpResponse {
    /** The status code. */
    status: number;
    /** Response headers, lowercased. */
    headers: Record<string, string>;
    /** The body as text. */
    body: string;
}

/** A rectangle in screen points, origin at the top left of the main display. */
interface Frame {
    /** Left. */
    x: number;
    /** Top. */
    y: number;
    /** Width. */
    w: number;
    /** Height. */
    h: number;
}

/** A window of a running app. */
interface WindowInfo {
    /** Its app's process id. */
    pid: number;
    /** Its position in that app's window list. */
    index: number;
    /** The app's name. */
    app: string;
    /** The window's title. */
    title: string;
    /** Where it is. */
    frame: Frame;
    /** Whether it is minimized. */
    minimized: boolean;
}

/** A menu item of the app the user came from. */
interface MenuItemInfo {
    /** Titles from the menu bar down (`["File", "Export…"]`). */
    path: string[];
    /** Whether it can be pressed now. */
    enabled: boolean;
    /** Its key equivalent, if any. */
    shortcut?: string;
}

/** An installed app. */
interface AppInfo {
    /** Its action id (`app:…`). */
    id: string;
    /** Its name. */
    name: string;
    /** Its bundle or `.desktop` file. */
    path: string;
}

/** A file or folder that file search found. */
interface FileHit {
    /** Its absolute path. */
    path: string;
    /** Its name. */
    name: string;
    /** Whether it is a folder. */
    folder: boolean;
    /** The folder it is in, with the home folder written `~`. */
    where: string;
}

/** A running app with a user interface. */
interface RunningApp {
    /** Its process id. */
    pid: number;
    /** Its name. */
    name: string;
    /** Its bundle, when known. */
    path?: string;
}

/** An OAuth 2.0 authorization-code sign-in with PKCE, through a loopback redirect (`http://127.0.0.1:<port>/callback`). */
interface OAuthSpec {
    /** A name for the stored tokens (`github`). */
    provider: string;
    /** The provider's authorization endpoint. */
    authorizeUrl: string;
    /** The provider's token endpoint. */
    tokenUrl: string;
    /** The app's client id. */
    clientId: string;
    /** Scopes to ask for. */
    scopes?: string[];
}

/** A finished program. */
interface ProcessResult {
    /** Its exit code. */
    status: number;
    /** Its output. */
    stdout: string;
    /** Its error output. */
    stderr: string;
}

/** Writes to the host's log, prefixed with the plugin's id. `ctx.GetService("Log")`. */
interface LogService {
    /** An informational line. */
    Info(message: string): void;
    /** A warning. */
    Warn(message: string): void;
}

/** The plugin's own key-value data, saved to disk off the UI thread. Values are JSON-like. `ctx.GetService("Store")`. */
interface StoreService {
    /** The value, or `undefined`. */
    Get(key: string): any;
    /** Saves a value. */
    Set(key: string, value: any): void;
    /** Removes a value. */
    Delete(key: string): void;
    /** Every key. */
    Keys(): string[];
}

/** The values of the plugin's `AddPreference` settings. `ctx.GetService("Preferences")`. */
interface PreferencesService {
    /** A text, checkbox or dropdown preference. */
    Get(id: string): string | boolean | undefined;
    /** A secret preference, from the system keychain. */
    GetSecret(id: string): Promise<string | undefined>;
}

/** Short feedback at the foot of the launcher. `ctx.GetService("Toast")`. */
interface ToastService {
    /** Shows a message for a few seconds. */
    Show(message: string): void;
}

/** System notifications (macOS Notification Center, the Linux desktop's notifications): the way to tell the user something while the launcher is closed, such as a timer that finished. `ctx.GetService("Notify")`. */
interface NotifyService {
    /** Posts a notification with the plugin's name as its source. Rejects when the system can't show notifications (turned off for Rycast, or no notification service). The first one on macOS may ask the user to allow notifications for Rycast. Needs `notifications` in `permissions`. */
    Show(title: string, body?: string): Promise<void>;
}

/** Opens things with the system's default handler. `ctx.GetService("Open")`. */
interface OpenService {
    /** Opens a URL in the default browser (or its app). */
    Url(url: string): Promise<void>;
    /** Opens a file or folder (`~` is the home folder). Rejects when nothing exists there. */
    Path(path: string): Promise<void>;
}

/** The system clipboard. `ctx.GetService("Clipboard")`. */
interface ClipboardService {
    /** Copies text. Needs `clipboard.write` in `permissions`. */
    WriteText(text: string): Promise<void>;
    /** The clipboard's text. Needs `clipboard.read` in `permissions`. */
    ReadText(): Promise<string>;
}

/** Types into the app the user came from. `ctx.GetService("Paste")`. */
interface PasteService {
    /** Hides the launcher and pastes `text` into the previous app (the clipboard keeps it). Needs `clipboard.write` in `permissions`. */
    Text(text: string): Promise<void>;
}

/** HTTP requests, only to hosts the manifest lists as `net:<host>`. `ctx.GetService("Http")`. */
interface HttpService {
    /** Sends a request. Needs `net` in `permissions`. */
    Fetch(url: string, init?: HttpInit): Promise<HttpResponse>;
}

/** Browser sign-in; tokens are kept in the system keychain under the plugin. `ctx.GetService("OAuth")`. */
interface OAuthService {
    /** Signs in (or returns the stored tokens) and resolves with the token response. Needs `oauth` in `permissions`. */
    SignIn(spec: OAuthSpec): Promise<any>;
    /** Forgets the stored tokens. Needs `oauth` in `permissions`. */
    SignOut(provider: string): Promise<void>;
}

/** The plugin's own secrets in the system keychain. `ctx.GetService("Secrets")`. */
interface SecretsService {
    /** Reads a secret. */
    Get(name: string): Promise<string | undefined>;
    /** Stores a secret. */
    Set(name: string, value: string): Promise<void>;
    /** Removes a secret. */
    Delete(name: string): Promise<void>;
}

/** Other apps' windows (OS accessibility; macOS asks once for Accessibility access). `ctx.GetService("Windows")`. */
interface WindowsService {
    /** The previous app's windows, or every app's with `all`. Needs `accessibility` in `permissions`. */
    List(all?: boolean): Promise<WindowInfo[]>;
    /** Brings a window forward. Needs `accessibility` in `permissions`. */
    Focus(pid: number, index: number): Promise<void>;
    /** Moves and resizes a window. Needs `accessibility` in `permissions`. */
    Move(pid: number, index: number, frame: Frame): Promise<void>;
    /** Each display's frame. Needs `accessibility` in `permissions`. */
    Screens(): Promise<Frame[]>;
}

/** The menu bar of the app the user came from. `ctx.GetService("Menus")`. */
interface MenusService {
    /** Every menu item. Needs `accessibility` in `permissions`. */
    List(): Promise<MenuItemInfo[]>;
    /** Presses a menu item. Needs `accessibility` in `permissions`. */
    Press(path: string[]): Promise<void>;
}

/** Installed and running apps. `ctx.GetService("Apps")`. */
interface AppsService {
    /** Every installed app the launcher knows. */
    List(): AppInfo[];
    /** Running apps with a user interface. */
    Running(): Promise<RunningApp[]>;
    /** Opens an app by its action id. */
    Launch(id: string): Promise<void>;
    /** Quits a running app. Needs `apps` in `permissions`. */
    Quit(pid: number, force?: boolean): Promise<void>;
}

/** File search over the OS's own index (Spotlight on macOS, `plocate` on Linux), inside the folders set in the Files plugin's preferences. `ctx.GetService("Files")`. */
interface FilesService {
    /** Files and folders whose name matches, best first (at most `limit`, default 50). A query starting with `/` or `~` lists that path and its folder's matching children. A newer call ends an older one early, which then resolves with no hits. Needs `files.search` in `permissions`. */
    Search(query: string, limit?: number): Promise<FileHit[]>;
    /** Shows a file in the file manager. Needs `files.search` in `permissions`. */
    Reveal(path: string): Promise<void>;
}

/** Selected text in the app the user came from. `ctx.GetService("Selection")`. */
interface SelectionService {
    /** The selected text. Needs `selection` in `permissions`. */
    Get(): Promise<string>;
}

/** Named system actions only: lock, sleep, sleep-displays, screen-saver, restart, shut-down, log-out, open-trash, empty-trash, eject-all, toggle-dark-mode, toggle-hidden-files, show-desktop, volume-up, volume-down, mute, unmute, toggle-mute. Restart, shut down and log out happen at once: confirm first. `ctx.GetService("System")`. */
interface SystemService {
    /** Runs one. Resolves with a short note on where it landed (`Dark appearance`, `Trash is already empty`), or an empty string. Needs `system` in `permissions`. */
    Run(name: string): Promise<string>;
}

/** Runs a program. The strongest permission: the user is warned. `ctx.GetService("Process")`. */
interface ProcessService {
    /** Runs and waits (30 s at most). Needs `process` in `permissions`. */
    Run(program: string, args?: string[], stdin?: string): Promise<ProcessResult>;
}

/** Every service, by the name `ctx.GetService` takes. */
interface Services {
    Log: LogService;
    Store: StoreService;
    Preferences: PreferencesService;
    Toast: ToastService;
    Notify: NotifyService;
    Open: OpenService;
    Clipboard: ClipboardService;
    Paste: PasteService;
    Http: HttpService;
    OAuth: OAuthService;
    Secrets: SecretsService;
    Windows: WindowsService;
    Menus: MenusService;
    Apps: AppsService;
    Files: FilesService;
    Selection: SelectionService;
    System: SystemService;
    Process: ProcessService;
}

/** What a plugin's setup function receives. */
interface LauncherContext {
    /** The plugin's id. */
    readonly id: string;
    /** The contract version the host implements, such as `"0.1"`. */
    readonly contract: string;
    /** Returns a host service by name. A typo in the name is a type error. */
    GetService<K extends keyof Services>(name: K): Services[K];
    /** Adds a command to root search. The host withdraws it when the plugin unloads. */
    AddCommand(spec: CommandSpec): void;
    /** Adds (or replaces) a group of rows the host ranks in root search. Callable any time, not only in setup. */
    AddItems(spec: ItemsSpec): void;
    /** Adds a List, Grid, Detail or Form screen, and a root-search command that opens it. */
    AddView(spec: ViewSpec): void;
    /** Adds a row offered for any query (shown alone when nothing matches). */
    AddFallback(spec: FallbackSpec): void;
    /** Adds (or replaces) a set of calculator names and phrases. Callable any time, not only in setup; the calculator picks it up on the next keystroke. */
    AddCalc(spec: CalcSetSpec): void;
    /** Runs JavaScript on an interval or on each clipboard change. */
    AddBackgroundTask(spec: BackgroundTaskSpec): void;
    /** Expands a keyword wherever the user types. Callable any time; a keyword added twice replaces the first. */
    AddTextTrigger(spec: TextTriggerSpec): void;
    /** Withdraws a keyword this plugin added (a snippet was deleted or its keyword changed). Callable any time; an unknown keyword is ignored. */
    RemoveTextTrigger(spec: TextTriggerRef): void;
    /** Adds a setting to Settings → Extensions. */
    AddPreference(spec: PreferenceSpec): void;
}

/** What `defineLauncher` returns. Export it from the entry module. */
interface PluginDefinition {
    readonly __kind: "launcher";
}

/** `require("@rycast/plugin")`. */
interface PluginLibrary {
    /** The contract version the host implements, such as `"0.1"`. */
    readonly contract: string;
    /** Defines the plugin: `setup` runs once when it loads. Export the result from `init.js` (`module.exports = plugin.defineLauncher(...)`). */
    defineLauncher(setup: (ctx: LauncherContext) => void): PluginDefinition;
}

/** Loads a host module (`@rycast/*`) or a local plugin module (`@self/*`, `./...`). */
declare function require(id: "@rycast/plugin"): PluginLibrary;
declare function require(id: string): any;

declare var module: { exports: any };
declare var exports: any;

declare module "@rycast/plugin" {
    const plugin: PluginLibrary;
    export = plugin;
}

declare module "@self/*" {
    const mod: any;
    export = mod;
}
