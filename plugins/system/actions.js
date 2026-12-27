// Every system command: the host's named `System` action it runs, and whether it asks first.
// Restart, shut down and log out
// end the session, and emptying the Trash deletes for good, so those four ask.

/**
 * `icon` names a Lucide icon (https://lucide.dev/icons); `mac`: only macOS has it.
 * @typedef {{ mac?: boolean, id: string, title: string, icon: string, keywords: string[], confirm?: { title: string, body: string, button: string } }} SystemCommand
 */

const SESSION = "Apps with unsaved changes may ask you to save first.";

/** @type {SystemCommand[]} */
const COMMANDS = [
    { id: "lock", title: "Lock Screen", icon: "lock", keywords: ["lock", "away", "security"] },
    { id: "sleep", title: "Sleep", icon: "moon", keywords: ["suspend", "standby"] },
    { id: "sleep-displays", title: "Sleep Displays", icon: "monitor-off", keywords: ["screen off", "monitor", "display"] },
    { id: "screen-saver", title: "Start Screen Saver", icon: "monitor-play", keywords: ["screensaver"] },
    {
        id: "restart",
        title: "Restart",
        icon: "rotate-ccw",
        keywords: ["reboot"],
        confirm: { title: "Restart this computer?", body: SESSION, button: "Restart" },
    },
    {
        id: "shut-down",
        title: "Shut Down",
        icon: "power",
        keywords: ["power off", "shutdown", "turn off"],
        confirm: { title: "Shut down this computer?", body: SESSION, button: "Shut Down" },
    },
    {
        id: "log-out",
        title: "Log Out",
        icon: "log-out",
        keywords: ["sign out", "logout"],
        confirm: { title: "Log out now?", body: SESSION, button: "Log Out" },
    },
    { id: "open-trash", title: "Open Trash", icon: "trash-2", keywords: ["bin", "recycle"] },
    {
        id: "empty-trash",
        title: "Empty Trash",
        icon: "brush-cleaning",
        keywords: ["bin", "recycle", "delete"],
        confirm: { title: "Empty the Trash?", body: "Everything in the Trash is deleted for good.", button: "Empty Trash" },
    },
    { id: "eject-all", title: "Eject All Disks", icon: "eject", keywords: ["unmount", "drives", "volumes"] },
    { id: "toggle-dark-mode", title: "Toggle Dark Mode", icon: "sun-moon", keywords: ["appearance", "light mode", "theme"] },
    { id: "toggle-hidden-files", title: "Toggle Hidden Files", icon: "eye-off", keywords: ["finder", "dotfiles", "show hidden"] },
    { id: "show-desktop", title: "Show Desktop", icon: "monitor", keywords: ["hide windows"] },
    { id: "volume-up", title: "Turn Volume Up", icon: "volume-2", keywords: ["louder", "sound"] },
    { id: "volume-down", title: "Turn Volume Down", icon: "volume-1", keywords: ["quieter", "sound"] },
    { id: "toggle-mute", title: "Toggle Mute", icon: "volume-x", keywords: ["mute", "unmute", "sound", "silence"] },
    ...[0, 25, 50, 75, 100].map((n) => ({
        id: `set-volume:${n}`,
        title: `Set Volume to ${n}%`,
        icon: n === 0 ? "volume" : n < 75 ? "volume-1" : "volume-2",
        keywords: ["sound", "loudness"],
    })),
    { id: "play-pause", title: "Play / Pause", icon: "play", keywords: ["music", "media", "resume", "stop"] },
    { id: "next-track", title: "Next Track", icon: "skip-forward", keywords: ["music", "media", "skip", "song"] },
    { id: "previous-track", title: "Previous Track", icon: "skip-back", keywords: ["music", "media", "back", "song"] },
    { id: "toggle-bluetooth", title: "Toggle Bluetooth", icon: "bluetooth", keywords: ["wireless", "headphones"] },
    { id: "toggle-microphone", title: "Toggle Microphone Mute", icon: "mic-off", keywords: ["mic", "mute", "unmute", "input", "sound"] },
    { id: "toggle-wifi", title: "Toggle Wi-Fi", icon: "wifi", keywords: ["wireless", "network", "internet", "wlan"] },
    { id: "toggle-night-shift", title: "Toggle Night Shift", icon: "sunset", keywords: ["night light", "blue light", "warm", "display"] },
    { id: "hide-others", title: "Hide All Apps Except Frontmost", icon: "eye-off", keywords: ["hide others", "focus", "minimize"] },
    { id: "unhide-all", title: "Unhide All Hidden Apps", icon: "eye", keywords: ["show all", "restore", "unminimize"] },
    { id: "dismiss-notifications", title: "Dismiss Notifications", icon: "bell-off", keywords: ["clear", "banners", "alerts", "notification center"], mac: true },
    { id: "toggle-stage-manager", title: "Toggle Stage Manager", icon: "layers", keywords: ["windows", "strip", "arrange"], mac: true },
];

module.exports = { COMMANDS };
