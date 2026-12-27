// The pages of System Settings and the links that open them.
//
// Apple documents none of these links and changes them between versions, so after a macOS update run
// `scripts/check-settings-pages.sh` on a Mac: it opens each page and asks whether it was the right one.
// Pane ids and anchors come from the lists people keep, the newest read from macOS 26.2:
//   https://gist.github.com/rmcdongit/f66ff91e0dad78d4d6346a75ded4b751
//   https://github.com/bvanpeski/SystemPreferences
// Left out because they are reported to open the wrong page: Network's Firewall (macOS 26). Full Disk
// Access is reported to stop at Privacy & Security on 27.3, and still helps there.

/**
 * `pane` is the settings extension and `anchor` the place in it. `under` names the page a deeper one
 * is on. `icon` names a Lucide icon (https://lucide.dev/icons).
 * @typedef {{ id: string, title: string, icon: string, pane: string, anchor?: string, under?: string, keywords?: string[] }} Page
 */

const PRIVACY = "com.apple.settings.PrivacySecurity.extension";
const SHARING = "com.apple.Sharing-Settings.extension";
const KEYBOARD = "com.apple.Keyboard-Settings.extension";
const DESKTOP = "com.apple.Desktop-Settings.extension";
const WALLPAPER = "com.apple.Wallpaper-Settings.extension";

/** @type {Page[]} */
const MAIN = [
    { id: "apple-account", title: "Apple Account", icon: "circle-user", pane: "com.apple.systempreferences.AppleIDSettings", keywords: ["apple id", "icloud"] },
    { id: "wifi", title: "Wi-Fi", icon: "wifi", pane: "com.apple.wifi-settings-extension", keywords: ["wifi", "wireless", "internet"] },
    { id: "bluetooth", title: "Bluetooth", icon: "bluetooth", pane: "com.apple.BluetoothSettings", keywords: ["headphones", "airpods"] },
    { id: "network", title: "Network", icon: "network", pane: "com.apple.Network-Settings.extension", keywords: ["ethernet", "dns", "internet"] },
    { id: "vpn", title: "VPN", icon: "shield", pane: "com.apple.NetworkExtensionSettingsUI.NESettingsUIExtension" },
    { id: "battery", title: "Battery", icon: "battery-medium", pane: "com.apple.Battery-Settings.extension", keywords: ["power", "energy", "low power mode"] },
    { id: "general", title: "General", icon: "settings", pane: "com.apple.systempreferences.GeneralSettings" },
    { id: "accessibility", title: "Accessibility", icon: "accessibility", pane: "com.apple.Accessibility-Settings.extension", keywords: ["zoom", "voiceover", "reduce motion"] },
    { id: "appearance", title: "Appearance", icon: "contrast", pane: "com.apple.Appearance-Settings.extension", keywords: ["dark mode", "light mode", "accent color"] },
    // macOS 26 calls Control Center's page Menu Bar, and kept its id.
    { id: "menu-bar", title: "Menu Bar", icon: "panel-top", pane: "com.apple.ControlCenter-Settings.extension", keywords: ["control center"] },
    { id: "siri", title: "Apple Intelligence & Siri", icon: "sparkles", pane: "com.apple.Siri-Settings.extension" },
    { id: "desktop-dock", title: "Desktop & Dock", icon: "dock", pane: DESKTOP, keywords: ["mission control", "stage manager", "widgets", "default browser"] },
    { id: "displays", title: "Displays", icon: "monitor", pane: "com.apple.Displays-Settings.extension", keywords: ["screen", "monitor", "resolution", "brightness"] },
    { id: "spotlight", title: "Spotlight", icon: "search", pane: "com.apple.Spotlight-Settings.extension" },
    { id: "wallpaper", title: "Wallpaper", icon: "image", pane: WALLPAPER, keywords: ["background", "desktop picture"] },
    { id: "notifications", title: "Notifications", icon: "bell", pane: "com.apple.Notifications-Settings.extension", keywords: ["alerts", "banners"] },
    { id: "sound", title: "Sound", icon: "volume-2", pane: "com.apple.Sound-Settings.extension", keywords: ["audio", "volume", "output", "input", "speakers"] },
    { id: "focus", title: "Focus", icon: "moon", pane: "com.apple.Focus-Settings.extension", keywords: ["do not disturb", "dnd"] },
    { id: "screen-time", title: "Screen Time", icon: "hourglass", pane: "com.apple.Screen-Time-Settings.extension", keywords: ["app limits", "downtime"] },
    // "Lock Screen" is the command that locks it.
    { id: "lock-screen", title: "Lock Screen Options", icon: "lock", pane: "com.apple.Lock-Screen-Settings", keywords: ["display sleep", "require password"] },
    { id: "privacy-security", title: "Privacy & Security", icon: "hand", pane: PRIVACY, keywords: ["permissions"] },
    { id: "touch-id", title: "Touch ID & Password", icon: "fingerprint", pane: "com.apple.Touch-ID-Settings.extension", keywords: ["login password"] },
    { id: "users-groups", title: "Users & Groups", icon: "users", pane: "com.apple.Users-Groups-Settings.extension", keywords: ["accounts", "guest"] },
    { id: "internet-accounts", title: "Internet Accounts", icon: "at-sign", pane: "com.apple.Internet-Accounts-Settings.extension", keywords: ["mail", "google", "exchange"] },
    { id: "game-center", title: "Game Center", icon: "gamepad-2", pane: "com.apple.Game-Center-Settings" },
    { id: "keyboard", title: "Keyboard", icon: "keyboard", pane: KEYBOARD, keywords: ["key repeat", "input sources", "dictation"] },
    { id: "mouse", title: "Mouse", icon: "mouse", pane: "com.apple.Mouse-Settings.extension", keywords: ["tracking speed", "scroll"] },
    { id: "trackpad", title: "Trackpad", icon: "touchpad", pane: "com.apple.Trackpad-Settings.extension", keywords: ["gestures", "tap to click", "scroll"] },
    { id: "printers-scanners", title: "Printers & Scanners", icon: "printer", pane: "com.apple.Print-Scan-Settings.extension" },
];

/** @type {Page[]} */
const DEEPER = [
    { id: "about", title: "About This Mac", icon: "info", under: "General", pane: "com.apple.SystemProfiler.AboutExtension", keywords: ["serial number", "macos version"] },
    { id: "software-update", title: "Software Update", icon: "circle-arrow-down", under: "General", pane: "com.apple.Software-Update-Settings.extension", keywords: ["upgrade macos"] },
    { id: "storage", title: "Storage", icon: "hard-drive", under: "General", pane: "com.apple.settings.Storage", keywords: ["disk space"] },
    { id: "airdrop-handoff", title: "AirDrop & Handoff", icon: "radio", under: "General", pane: "com.apple.AirDrop-Handoff-Settings.extension", keywords: ["airplay receiver", "continuity"] },
    { id: "login-items", title: "Login Items & Extensions", icon: "list-checks", under: "General", pane: "com.apple.LoginItems-Settings.extension", keywords: ["startup", "launch at login", "background"] },
    { id: "language-region", title: "Language & Region", icon: "globe", under: "General", pane: "com.apple.Localization-Settings.extension", keywords: ["locale", "date format"] },
    { id: "date-time", title: "Date & Time", icon: "clock", under: "General", pane: "com.apple.Date-Time-Settings.extension", keywords: ["time zone"] },
    { id: "sharing", title: "Sharing", icon: "share-2", under: "General", pane: SHARING, keywords: ["computer name", "hostname"] },
    { id: "screen-sharing", title: "Screen Sharing", icon: "screen-share", under: "Sharing", pane: SHARING, anchor: "Services_ScreenSharing", keywords: ["vnc"] },
    { id: "file-sharing", title: "File Sharing", icon: "folder-open", under: "Sharing", pane: SHARING, anchor: "Services_PersonalFileSharing", keywords: ["smb"] },
    { id: "remote-login", title: "Remote Login (SSH)", icon: "terminal", under: "Sharing", pane: SHARING, anchor: "Services_RemoteLogin" },
    { id: "time-machine", title: "Time Machine", icon: "history", under: "General", pane: "com.apple.Time-Machine-Settings.extension", keywords: ["backup"] },
    { id: "transfer-reset", title: "Transfer or Reset", icon: "rotate-ccw", under: "General", pane: "com.apple.Transfer-Reset-Settings.extension", keywords: ["erase", "migration"] },
    { id: "startup-disk", title: "Startup Disk", icon: "hard-drive", under: "General", pane: "com.apple.Startup-Disk-Settings.extension", keywords: ["boot"] },
    { id: "keyboard-shortcuts", title: "Keyboard Shortcuts", icon: "command", under: "Keyboard", pane: KEYBOARD, anchor: "Shortcuts", keywords: ["hotkeys", "modifier keys"] },
    { id: "hot-corners", title: "Hot Corners", icon: "scan", under: "Desktop & Dock", pane: DESKTOP, anchor: "HotCorners" },
    { id: "screen-saver", title: "Screen Saver", icon: "monitor-play", under: "Wallpaper", pane: WALLPAPER, anchor: "ScreenSaver", keywords: ["screensaver"] },
    { id: "filevault", title: "FileVault", icon: "vault", under: "Privacy & Security", pane: PRIVACY, anchor: "FileVault", keywords: ["disk encryption"] },
    { id: "lockdown-mode", title: "Lockdown Mode", icon: "shield-alert", under: "Privacy & Security", pane: PRIVACY, anchor: "LockdownMode" },
];

/**
 * A list of the apps allowed to use something. What shares its name with an app or another page is
 * titled "Privacy: …", so that "camera" still finds Open Camera first and "photos" the app.
 * @param {string} id @param {string} title @param {string} icon @param {string} anchor @param {string[]} [keywords]
 * @returns {Page}
 */
function privacy(id, title, icon, anchor, keywords = []) {
    return { id: `privacy-${id}`, title, icon, under: "Privacy & Security", pane: PRIVACY, anchor: `Privacy_${anchor}`, keywords: ["privacy", "permission", ...keywords] };
}

const PRIVACY_LISTS = [
    privacy("location", "Location Services", "map-pin", "LocationServices", ["gps"]),
    privacy("calendars", "Privacy: Calendars", "calendar", "Calendars"),
    privacy("contacts", "Privacy: Contacts", "contact", "Contacts"),
    privacy("files-folders", "Privacy: Files & Folders", "folder", "FilesAndFolders"),
    privacy("full-disk-access", "Full Disk Access", "hard-drive", "AllFiles"),
    privacy("homekit", "Privacy: HomeKit", "house", "HomeKit"),
    privacy("media", "Privacy: Media & Apple Music", "music", "Media"),
    privacy("passkeys", "Passkeys Access for Web Browsers", "key-round", "PasskeyAccess"),
    privacy("photos", "Privacy: Photos", "image", "Photos"),
    privacy("reminders", "Privacy: Reminders", "list-todo", "Reminders"),
    privacy("accessibility", "System & App Protection Override", "accessibility", "Accessibility", ["accessibility", "privacy", "control your computer"]),
    privacy("app-management", "App Management", "layout-grid", "AppBundles"),
    privacy("automation", "Automation", "workflow", "Automation", ["applescript", "apple events"]),
    privacy("bluetooth", "Privacy: Bluetooth", "bluetooth", "Bluetooth"),
    privacy("camera", "Privacy: Camera", "camera", "Camera", ["webcam"]),
    privacy("developer-tools", "Developer Tools", "hammer", "DevTools"),
    privacy("focus", "Privacy: Focus", "moon", "Focus"),
    privacy("input-monitoring", "Input Monitoring", "keyboard", "ListenEvent", ["keystrokes"]),
    privacy("microphone", "Privacy: Microphone", "mic", "Microphone", ["audio"]),
    privacy("motion", "Privacy: Motion & Fitness", "activity", "Motion"),
    privacy("remote-desktop", "Remote Desktop", "screen-share", "RemoteDesktop"),
    privacy("screen-recording", "Screen & System Audio Recording", "monitor-dot", "ScreenCapture", ["screenshot", "capture"]),
    privacy("speech-recognition", "Speech Recognition", "audio-lines", "SpeechRecognition", ["dictation"]),
    privacy("analytics", "Analytics & Improvements", "chart-line", "Analytics"),
    privacy("advertising", "Apple Advertising", "megaphone", "Advertising", ["ads"]),
];

const PAGES = [...MAIN, ...DEEPER, ...PRIVACY_LISTS];

/** @param {Page} page */
function link(page) {
    return `x-apple.systempreferences:${page.pane}${page.anchor ? `?${page.anchor}` : ""}`;
}

module.exports = { PAGES, link };
