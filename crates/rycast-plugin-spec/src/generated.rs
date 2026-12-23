//! Generated from crates/rycast-plugin-spec/contract.json by `cargo run -p rycast-plugin-spec -- --write`. Do not edit.

use crate::Need;

/// Every service method in the contract, named service then method (`Store.Get` is `StoreGet`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    /// `Log.Info`: An informational line.
    LogInfo,
    /// `Log.Warn`: A warning.
    LogWarn,
    /// `Environment.Get`: What is true now.
    EnvironmentGet,
    /// `Store.Get`: The value, or `undefined`.
    StoreGet,
    /// `Store.Set`: Saves a value.
    StoreSet,
    /// `Store.Delete`: Removes a value.
    StoreDelete,
    /// `Store.Keys`: Every key.
    StoreKeys,
    /// `Preferences.Get`: A text, checkbox or dropdown preference.
    PreferencesGet,
    /// `Preferences.GetSecret`: A secret preference, from the system keychain.
    PreferencesGetSecret,
    /// `Toast.Show`: Shows a toast: plain for three seconds, with buttons for eight, `animated` until it is replaced or hidden. Resolves with the `id` of the button the user pressed, or `undefined` once it is gone (timed out, hidden, or replaced).
    ToastShow,
    /// `Toast.Hide`: Hides the plugin's toast (only the one with this `id`, when given).
    ToastHide,
    /// `HUD.Show`: Closes the launcher and shows `title` for two seconds.
    HUDShow,
    /// `Alert.Confirm`: Shows the question over the launcher (opening it if it is closed) and resolves with whether the user pressed the primary button. One question shows at a time: later ones wait their turn.
    AlertConfirm,
    /// `Notify.Show`: Posts a notification with the plugin's name as its source. Rejects when the system can't show notifications (turned off for Blood Type, or no notification service). The first one on macOS may ask the user to allow notifications for Blood Type.
    NotifyShow,
    /// `Banner.Show`: Shows the banner. Resolves with the id of the button pressed, or null when Cancel was pressed or it timed out or was replaced.
    BannerShow,
    /// `Banner.Hide`: Takes down the banner with this id, if it still shows (its `Show` resolves with null).
    BannerHide,
    /// `Calendar.Access`: Whether Blood Type may read calendars. Never asks.
    CalendarAccess,
    /// `Calendar.RequestAccess`: Asks the system for access if the user hasn't been asked yet, and resolves with the answer. Call it from something the user did (opening a view), never from a background task.
    CalendarRequestAccess,
    /// `Calendar.Calendars`: Every calendar. Rejects without access.
    CalendarCalendars,
    /// `Calendar.Events`: The occurrences overlapping `start`..`end` (milliseconds since 1970), recurring ones expanded, in start order. Rejects without access.
    CalendarEvents,
    /// `Calendar.Attendees`: Who is invited to the occurrence `id`, the organizer first. Read for one event at a time, so lists stay light.
    CalendarAttendees,
    /// `Open.Url`: Opens a URL in the default browser (or its app).
    OpenUrl,
    /// `Open.Path`: Opens a file or folder (`~` is the home folder). Rejects when nothing exists there.
    OpenPath,
    /// `Open.With`: Opens a URL, file or folder in `app` (its name, like `Safari`, or its path). Rejects when no installed app has that name.
    OpenWith,
    /// `Clipboard.WriteText`: Copies text.
    ClipboardWriteText,
    /// `Clipboard.ReadText`: The clipboard's text.
    ClipboardReadText,
    /// `Paste.Text`: Hides the launcher and pastes `text` into the previous app (the clipboard keeps it); `options.cursor` then moves the caret back into it.
    PasteText,
    /// `Http.Fetch`: Sends a request.
    HttpFetch,
    /// `OAuth.SignIn`: Signs in (or returns the stored tokens) and resolves with the token response.
    OAuthSignIn,
    /// `OAuth.SignOut`: Forgets the stored tokens.
    OAuthSignOut,
    /// `Secrets.Get`: Reads a secret.
    SecretsGet,
    /// `Secrets.Set`: Stores a secret.
    SecretsSet,
    /// `Secrets.Delete`: Removes a secret.
    SecretsDelete,
    /// `Accessibility.Granted`: Whether Blood Type has the access now. Always `true` where the OS has no such switch.
    AccessibilityGranted,
    /// `Accessibility.Request`: Lists Blood Type in the OS's Accessibility settings and opens them, so the user can switch it on. macOS shows its own prompt too, the first time only.
    AccessibilityRequest,
    /// `Windows.List`: The previous app's windows, or every app's with `all`.
    WindowsList,
    /// `Windows.Focused`: The window in front: the focused window of the app in front, or of the app Blood Type opened over while Blood Type is in front. With `pid` (from `Apps.Running`), that app's window instead, in front or not: its focused window, else its main one, else its first. Never a sheet, a popover or a minimized window; `undefined` when there is none (an app still starting up has none yet).
    WindowsFocused,
    /// `Windows.Focus`: Brings a window forward.
    WindowsFocus,
    /// `Windows.Move`: Moves and resizes a window, and resolves with where it really landed (apps round sizes to their own grid or keep a minimum size).
    WindowsMove,
    /// `Windows.SetFullscreen`: Enters or leaves the OS's own fullscreen. Resolves once the window says it has switched; the animation runs on for about half a second after.
    WindowsSetFullscreen,
    /// `Windows.Screens`: Every display.
    WindowsScreens,
    /// `Menus.List`: Every menu item of the app the user came from (the Apple menu left out), in menu order. Hidden items, separators and submenus' own rows are left out; disabled items come with `enabled: false`.
    MenusList,
    /// `Menus.Press`: Closes the launcher, brings the app the user came from forward and presses the menu item at `path` (as `List` gave it).
    MenusPress,
    /// `Apps.Running`: Running apps with a user interface.
    AppsRunning,
    /// `Apps.Frontmost`: The app that was frontmost when Blood Type opened: the one paste, menus and the selection act on. `undefined` when none was (or it isn't known yet).
    AppsFrontmost,
    /// `Apps.Quit`: Quits a running app.
    AppsQuit,
    /// `Files.Search`: Files and folders whose name matches, best first (at most `limit`, default 50). A query starting with `/` or `~` lists that path and its folder's matching children. A newer call ends an older one early, which then resolves with no hits.
    FilesSearch,
    /// `Files.Reveal`: Shows a file in the file manager.
    FilesReveal,
    /// `Files.Trash`: Moves files or folders to the Trash (`~` is home). Rejects naming the first that couldn't move; the ones before it stay moved.
    FilesTrash,
    /// `Selection.Get`: The selected text.
    SelectionGet,
    /// `Selection.Files`: The paths of the files and folders selected in Finder, when Finder was the frontmost app when Blood Type opened (Raycast's `getSelectedFinderItems`). Rejects when it wasn't, and on Linux. The first call may ask to let Blood Type control Finder.
    SelectionFiles,
    /// `System.Run`: Runs one. Resolves with a short note on where it landed (`Dark appearance`, `Trash is already empty`), or an empty string.
    SystemRun,
    /// `Process.Run`: Runs and waits (30 s by default; `options.timeout` changes it). The program is looked up on the `PATH` the user's login shell sets, so tools from Homebrew or rustup are found even when Blood Type was started from the Dock. Rejects when it isn't installed, `cwd` isn't a folder or it runs out of time (it is stopped); a non-zero exit resolves, with its `status`.
    ProcessRun,
    /// `MCP.Call`: Calls `tool` of `server` (as Code Mode names them: `tools.<server>.<tool>`) and resolves with its result: the structured result, JSON a text result holds, or the text. Rejects with the server's error, or when OpenCode isn't reachable.
    MCPCall,
    /// `BloodType.Run`: Runs a command as the CLI does, with the same answer, and resolves with its reply (`reply` names its kind). Rejects with the reason when Blood Type refuses or fails it, when the command isn't one plugins may send, or when it changes something and `bloodtype` isn't granted.
    BloodTypeRun,
}

impl Method {
    /// Every method, in contract order.
    pub const ALL: &'static [Method] = &[
        Method::LogInfo,
        Method::LogWarn,
        Method::EnvironmentGet,
        Method::StoreGet,
        Method::StoreSet,
        Method::StoreDelete,
        Method::StoreKeys,
        Method::PreferencesGet,
        Method::PreferencesGetSecret,
        Method::ToastShow,
        Method::ToastHide,
        Method::HUDShow,
        Method::AlertConfirm,
        Method::NotifyShow,
        Method::BannerShow,
        Method::BannerHide,
        Method::CalendarAccess,
        Method::CalendarRequestAccess,
        Method::CalendarCalendars,
        Method::CalendarEvents,
        Method::CalendarAttendees,
        Method::OpenUrl,
        Method::OpenPath,
        Method::OpenWith,
        Method::ClipboardWriteText,
        Method::ClipboardReadText,
        Method::PasteText,
        Method::HttpFetch,
        Method::OAuthSignIn,
        Method::OAuthSignOut,
        Method::SecretsGet,
        Method::SecretsSet,
        Method::SecretsDelete,
        Method::AccessibilityGranted,
        Method::AccessibilityRequest,
        Method::WindowsList,
        Method::WindowsFocused,
        Method::WindowsFocus,
        Method::WindowsMove,
        Method::WindowsSetFullscreen,
        Method::WindowsScreens,
        Method::MenusList,
        Method::MenusPress,
        Method::AppsRunning,
        Method::AppsFrontmost,
        Method::AppsQuit,
        Method::FilesSearch,
        Method::FilesReveal,
        Method::FilesTrash,
        Method::SelectionGet,
        Method::SelectionFiles,
        Method::SystemRun,
        Method::ProcessRun,
        Method::MCPCall,
        Method::BloodTypeRun,
    ];

    /// The service it belongs to (`ctx.GetService(name)`).
    pub fn service(self) -> &'static str {
        match self {
            Method::LogInfo => "Log",
            Method::LogWarn => "Log",
            Method::EnvironmentGet => "Environment",
            Method::StoreGet => "Store",
            Method::StoreSet => "Store",
            Method::StoreDelete => "Store",
            Method::StoreKeys => "Store",
            Method::PreferencesGet => "Preferences",
            Method::PreferencesGetSecret => "Preferences",
            Method::ToastShow => "Toast",
            Method::ToastHide => "Toast",
            Method::HUDShow => "HUD",
            Method::AlertConfirm => "Alert",
            Method::NotifyShow => "Notify",
            Method::BannerShow => "Banner",
            Method::BannerHide => "Banner",
            Method::CalendarAccess => "Calendar",
            Method::CalendarRequestAccess => "Calendar",
            Method::CalendarCalendars => "Calendar",
            Method::CalendarEvents => "Calendar",
            Method::CalendarAttendees => "Calendar",
            Method::OpenUrl => "Open",
            Method::OpenPath => "Open",
            Method::OpenWith => "Open",
            Method::ClipboardWriteText => "Clipboard",
            Method::ClipboardReadText => "Clipboard",
            Method::PasteText => "Paste",
            Method::HttpFetch => "Http",
            Method::OAuthSignIn => "OAuth",
            Method::OAuthSignOut => "OAuth",
            Method::SecretsGet => "Secrets",
            Method::SecretsSet => "Secrets",
            Method::SecretsDelete => "Secrets",
            Method::AccessibilityGranted => "Accessibility",
            Method::AccessibilityRequest => "Accessibility",
            Method::WindowsList => "Windows",
            Method::WindowsFocused => "Windows",
            Method::WindowsFocus => "Windows",
            Method::WindowsMove => "Windows",
            Method::WindowsSetFullscreen => "Windows",
            Method::WindowsScreens => "Windows",
            Method::MenusList => "Menus",
            Method::MenusPress => "Menus",
            Method::AppsRunning => "Apps",
            Method::AppsFrontmost => "Apps",
            Method::AppsQuit => "Apps",
            Method::FilesSearch => "Files",
            Method::FilesReveal => "Files",
            Method::FilesTrash => "Files",
            Method::SelectionGet => "Selection",
            Method::SelectionFiles => "Selection",
            Method::SystemRun => "System",
            Method::ProcessRun => "Process",
            Method::MCPCall => "MCP",
            Method::BloodTypeRun => "BloodType",
        }
    }

    /// Its name on the service object.
    pub fn name(self) -> &'static str {
        match self {
            Method::LogInfo => "Info",
            Method::LogWarn => "Warn",
            Method::EnvironmentGet => "Get",
            Method::StoreGet => "Get",
            Method::StoreSet => "Set",
            Method::StoreDelete => "Delete",
            Method::StoreKeys => "Keys",
            Method::PreferencesGet => "Get",
            Method::PreferencesGetSecret => "GetSecret",
            Method::ToastShow => "Show",
            Method::ToastHide => "Hide",
            Method::HUDShow => "Show",
            Method::AlertConfirm => "Confirm",
            Method::NotifyShow => "Show",
            Method::BannerShow => "Show",
            Method::BannerHide => "Hide",
            Method::CalendarAccess => "Access",
            Method::CalendarRequestAccess => "RequestAccess",
            Method::CalendarCalendars => "Calendars",
            Method::CalendarEvents => "Events",
            Method::CalendarAttendees => "Attendees",
            Method::OpenUrl => "Url",
            Method::OpenPath => "Path",
            Method::OpenWith => "With",
            Method::ClipboardWriteText => "WriteText",
            Method::ClipboardReadText => "ReadText",
            Method::PasteText => "Text",
            Method::HttpFetch => "Fetch",
            Method::OAuthSignIn => "SignIn",
            Method::OAuthSignOut => "SignOut",
            Method::SecretsGet => "Get",
            Method::SecretsSet => "Set",
            Method::SecretsDelete => "Delete",
            Method::AccessibilityGranted => "Granted",
            Method::AccessibilityRequest => "Request",
            Method::WindowsList => "List",
            Method::WindowsFocused => "Focused",
            Method::WindowsFocus => "Focus",
            Method::WindowsMove => "Move",
            Method::WindowsSetFullscreen => "SetFullscreen",
            Method::WindowsScreens => "Screens",
            Method::MenusList => "List",
            Method::MenusPress => "Press",
            Method::AppsRunning => "Running",
            Method::AppsFrontmost => "Frontmost",
            Method::AppsQuit => "Quit",
            Method::FilesSearch => "Search",
            Method::FilesReveal => "Reveal",
            Method::FilesTrash => "Trash",
            Method::SelectionGet => "Get",
            Method::SelectionFiles => "Files",
            Method::SystemRun => "Run",
            Method::ProcessRun => "Run",
            Method::MCPCall => "Call",
            Method::BloodTypeRun => "Run",
        }
    }

    /// Whether it answers at once (`Store.Get`) rather than with a promise.
    pub fn sync(self) -> bool {
        matches!(self, Method::LogInfo | Method::LogWarn | Method::EnvironmentGet | Method::StoreGet | Method::StoreSet | Method::StoreDelete | Method::StoreKeys | Method::PreferencesGet | Method::ToastHide | Method::HUDShow)
    }

    /// The permission it needs, if any.
    pub fn need(self) -> Option<Need> {
        match self {
            Method::LogInfo => None,
            Method::LogWarn => None,
            Method::EnvironmentGet => None,
            Method::StoreGet => None,
            Method::StoreSet => None,
            Method::StoreDelete => None,
            Method::StoreKeys => None,
            Method::PreferencesGet => None,
            Method::PreferencesGetSecret => None,
            Method::ToastShow => None,
            Method::ToastHide => None,
            Method::HUDShow => None,
            Method::AlertConfirm => None,
            Method::NotifyShow => Some(Need::Permission(Permission::Notifications)),
            Method::BannerShow => Some(Need::Permission(Permission::Notifications)),
            Method::BannerHide => Some(Need::Permission(Permission::Notifications)),
            Method::CalendarAccess => Some(Need::Permission(Permission::Calendar)),
            Method::CalendarRequestAccess => Some(Need::Permission(Permission::Calendar)),
            Method::CalendarCalendars => Some(Need::Permission(Permission::Calendar)),
            Method::CalendarEvents => Some(Need::Permission(Permission::Calendar)),
            Method::CalendarAttendees => Some(Need::Permission(Permission::Calendar)),
            Method::OpenUrl => None,
            Method::OpenPath => None,
            Method::OpenWith => None,
            Method::ClipboardWriteText => Some(Need::Permission(Permission::ClipboardWrite)),
            Method::ClipboardReadText => Some(Need::Permission(Permission::ClipboardRead)),
            Method::PasteText => Some(Need::Permission(Permission::ClipboardWrite)),
            Method::HttpFetch => Some(Need::AnyHost(HostPermission::Net)),
            Method::OAuthSignIn => Some(Need::Permission(Permission::Oauth)),
            Method::OAuthSignOut => Some(Need::Permission(Permission::Oauth)),
            Method::SecretsGet => None,
            Method::SecretsSet => None,
            Method::SecretsDelete => None,
            Method::AccessibilityGranted => Some(Need::Permission(Permission::Accessibility)),
            Method::AccessibilityRequest => Some(Need::Permission(Permission::Accessibility)),
            Method::WindowsList => Some(Need::Permission(Permission::Accessibility)),
            Method::WindowsFocused => Some(Need::Permission(Permission::Accessibility)),
            Method::WindowsFocus => Some(Need::Permission(Permission::Accessibility)),
            Method::WindowsMove => Some(Need::Permission(Permission::Accessibility)),
            Method::WindowsSetFullscreen => Some(Need::Permission(Permission::Accessibility)),
            Method::WindowsScreens => Some(Need::Permission(Permission::Accessibility)),
            Method::MenusList => Some(Need::Permission(Permission::Accessibility)),
            Method::MenusPress => Some(Need::Permission(Permission::Accessibility)),
            Method::AppsRunning => None,
            Method::AppsFrontmost => None,
            Method::AppsQuit => Some(Need::Permission(Permission::Apps)),
            Method::FilesSearch => Some(Need::Permission(Permission::FilesSearch)),
            Method::FilesReveal => Some(Need::Permission(Permission::FilesSearch)),
            Method::FilesTrash => Some(Need::Permission(Permission::FilesTrash)),
            Method::SelectionGet => Some(Need::Permission(Permission::Selection)),
            Method::SelectionFiles => Some(Need::Permission(Permission::Selection)),
            Method::SystemRun => Some(Need::Permission(Permission::System)),
            Method::ProcessRun => Some(Need::Permission(Permission::Process)),
            Method::MCPCall => Some(Need::Permission(Permission::Mcp)),
            Method::BloodTypeRun => None,
        }
    }
}

/// Every permission in the contract. One written `<name>:<host>` carries the host.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    /// `clipboard.write`: Copy text and paste it into the previous app.
    ClipboardWrite,
    /// `notifications`: Show system notifications.
    Notifications,
    /// `clipboard.read`: Read the clipboard and see every new copy (password managers' entries excluded).
    ClipboardRead,
    /// `selection`: Read what is selected in the app you came from: text, or files in Finder.
    Selection,
    /// `calendar`: Read your calendars and events.
    Calendar,
    /// `net:<host>`: Send HTTP requests to that host.
    Net(String),
    /// `oauth`: Sign in to a web service in the browser and keep its tokens.
    Oauth,
    /// `accessibility`: See, move and focus other apps' windows and press their menu items.
    Accessibility,
    /// `apps`: Quit running apps.
    Apps,
    /// `apps.watch`: See which apps launch, quit and come to the front.
    AppsWatch,
    /// `files.search`: Search file names and show files in the file manager.
    FilesSearch,
    /// `files.trash`: Move files and folders to the Trash.
    FilesTrash,
    /// `files.watch:<path>`: See which files change in that folder and the folders in it.
    FilesWatch(String),
    /// `system`: Run named system actions (lock, sleep, dark mode, volume…).
    System,
    /// `text.expand`: Expand keywords wherever you type.
    TextExpand,
    /// `process`: Run programs on this computer.
    Process,
    /// `mcp`: Call tools of the MCP servers set up in OpenCode.
    Mcp,
    /// `bloodtype`: Run Blood Type's own commands that change something: run actions, ask Quick AI, bind hotkeys, set aliases, open Settings.
    Bloodtype,
}

/// The permissions that carry a host, without one: what a method like `Http.Fetch` needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostPermission {
    Net,
    FilesWatch,
}

impl HostPermission {
    /// Its prefix (`net`).
    pub fn prefix(self) -> &'static str {
        match self {
            HostPermission::Net => "net",
            HostPermission::FilesWatch => "files.watch",
        }
    }

    /// The permission for `host`.
    pub fn with(self, host: String) -> Permission {
        match self {
            HostPermission::Net => Permission::Net(host),
            HostPermission::FilesWatch => Permission::FilesWatch(host),
        }
    }
}

impl Permission {
    /// What it allows, for the question the user is asked.
    pub fn doc(&self) -> &'static str {
        match self {
            Permission::ClipboardWrite => "Copy text and paste it into the previous app.",
            Permission::Notifications => "Show system notifications.",
            Permission::ClipboardRead => "Read the clipboard and see every new copy (password managers' entries excluded).",
            Permission::Selection => "Read what is selected in the app you came from: text, or files in Finder.",
            Permission::Calendar => "Read your calendars and events.",
            Permission::Net(_) => "Send HTTP requests to that host.",
            Permission::Oauth => "Sign in to a web service in the browser and keep its tokens.",
            Permission::Accessibility => "See, move and focus other apps' windows and press their menu items.",
            Permission::Apps => "Quit running apps.",
            Permission::AppsWatch => "See which apps launch, quit and come to the front.",
            Permission::FilesSearch => "Search file names and show files in the file manager.",
            Permission::FilesTrash => "Move files and folders to the Trash.",
            Permission::FilesWatch(_) => "See which files change in that folder and the folders in it.",
            Permission::System => "Run named system actions (lock, sleep, dark mode, volume…).",
            Permission::TextExpand => "Expand keywords wherever you type.",
            Permission::Process => "Run programs on this computer.",
            Permission::Mcp => "Call tools of the MCP servers set up in OpenCode.",
            Permission::Bloodtype => "Run Rycast's own commands that change something: run actions, ask Quick AI, bind hotkeys, set aliases, open Settings.",
        }
    }

    /// Whether a user plugin must ask before using it.
    pub fn prompt(&self) -> bool {
        match self {
            Permission::ClipboardWrite => false,
            Permission::Notifications => false,
            Permission::ClipboardRead => true,
            Permission::Selection => true,
            Permission::Calendar => true,
            Permission::Net(_) => true,
            Permission::Oauth => true,
            Permission::Accessibility => true,
            Permission::Apps => true,
            Permission::AppsWatch => true,
            Permission::FilesSearch => true,
            Permission::FilesTrash => true,
            Permission::FilesWatch(_) => true,
            Permission::System => true,
            Permission::TextExpand => true,
            Permission::Process => true,
            Permission::Mcp => true,
            Permission::Bloodtype => true,
        }
    }

    /// The host-carrying kind it is, if it carries a host.
    pub fn host_kind(&self) -> Option<HostPermission> {
        match self {
            Permission::Net(_) => Some(HostPermission::Net),
            Permission::FilesWatch(_) => Some(HostPermission::FilesWatch),
            _ => None,
        }
    }

    /// The one written `text` (`clipboard.read`, `net:api.github.com`).
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "clipboard.write" => Some(Permission::ClipboardWrite),
            "notifications" => Some(Permission::Notifications),
            "clipboard.read" => Some(Permission::ClipboardRead),
            "selection" => Some(Permission::Selection),
            "calendar" => Some(Permission::Calendar),
            "oauth" => Some(Permission::Oauth),
            "accessibility" => Some(Permission::Accessibility),
            "apps" => Some(Permission::Apps),
            "apps.watch" => Some(Permission::AppsWatch),
            "files.search" => Some(Permission::FilesSearch),
            "files.trash" => Some(Permission::FilesTrash),
            "system" => Some(Permission::System),
            "text.expand" => Some(Permission::TextExpand),
            "process" => Some(Permission::Process),
            "mcp" => Some(Permission::Mcp),
            "bloodtype" => Some(Permission::Bloodtype),
            // Its name in plugins and grants from before the app became Blood Type.
            "rycast" => Some(Permission::Bloodtype),
            _ => {
                let (prefix, host) = text.split_once(':').filter(|(_, h)| !h.is_empty())?;
                match prefix {
                    "net" => Some(Permission::Net(host.to_owned())),
                    "files.watch" => Some(Permission::FilesWatch(host.to_owned())),
                    _ => None,
                }
            }
        }
    }

    pub(crate) fn write(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Permission::ClipboardWrite => f.write_str("clipboard.write"),
            Permission::Notifications => f.write_str("notifications"),
            Permission::ClipboardRead => f.write_str("clipboard.read"),
            Permission::Selection => f.write_str("selection"),
            Permission::Calendar => f.write_str("calendar"),
            Permission::Net(host) => write!(f, "net:{host}"),
            Permission::Oauth => f.write_str("oauth"),
            Permission::Accessibility => f.write_str("accessibility"),
            Permission::Apps => f.write_str("apps"),
            Permission::AppsWatch => f.write_str("apps.watch"),
            Permission::FilesSearch => f.write_str("files.search"),
            Permission::FilesTrash => f.write_str("files.trash"),
            Permission::FilesWatch(host) => write!(f, "files.watch:{host}"),
            Permission::System => f.write_str("system"),
            Permission::TextExpand => f.write_str("text.expand"),
            Permission::Process => f.write_str("process"),
            Permission::Mcp => f.write_str("mcp"),
            Permission::Bloodtype => f.write_str("bloodtype"),
        }
    }
}
