// Every system command: the host's named `System` action it runs, and whether it asks first.
// Names, grouping and which ones confirm follow Tinycast
// (`Tinycast/Features/SystemActions/Model/SystemAction.swift`): restart, shut down and log out
// end the session, and emptying the Trash deletes for good, so those four ask.

/**
 * @typedef {{ id: string, title: string, icon: string, keywords: string[], confirm?: { title: string, body: string, button: string } }} SystemCommand
 */

const SESSION = "Apps with unsaved changes may ask you to save first.";

/** @type {SystemCommand[]} */
const COMMANDS = [
    { id: "lock", title: "Lock Screen", icon: "🔒", keywords: ["lock", "away", "security"] },
    { id: "sleep", title: "Sleep", icon: "💤", keywords: ["suspend", "standby"] },
    { id: "sleep-displays", title: "Sleep Displays", icon: "🌑", keywords: ["screen off", "monitor", "display"] },
    { id: "screen-saver", title: "Start Screen Saver", icon: "🌌", keywords: ["screensaver"] },
    {
        id: "restart",
        title: "Restart",
        icon: "🔄",
        keywords: ["reboot"],
        confirm: { title: "Restart this computer?", body: SESSION, button: "Restart" },
    },
    {
        id: "shut-down",
        title: "Shut Down",
        icon: "⏻",
        keywords: ["power off", "shutdown", "turn off"],
        confirm: { title: "Shut down this computer?", body: SESSION, button: "Shut Down" },
    },
    {
        id: "log-out",
        title: "Log Out",
        icon: "🚪",
        keywords: ["sign out", "logout"],
        confirm: { title: "Log out now?", body: SESSION, button: "Log Out" },
    },
    { id: "open-trash", title: "Open Trash", icon: "🗑️", keywords: ["bin", "recycle"] },
    {
        id: "empty-trash",
        title: "Empty Trash",
        icon: "🧹",
        keywords: ["bin", "recycle", "delete"],
        confirm: { title: "Empty the Trash?", body: "Everything in the Trash is deleted for good.", button: "Empty Trash" },
    },
    { id: "eject-all", title: "Eject All Disks", icon: "⏏️", keywords: ["unmount", "drives", "volumes"] },
    { id: "toggle-dark-mode", title: "Toggle Dark Mode", icon: "🌓", keywords: ["appearance", "light mode", "theme"] },
    { id: "toggle-hidden-files", title: "Toggle Hidden Files", icon: "👁️", keywords: ["finder", "dotfiles", "show hidden"] },
    { id: "show-desktop", title: "Show Desktop", icon: "🖼️", keywords: ["hide windows"] },
    { id: "volume-up", title: "Turn Volume Up", icon: "🔊", keywords: ["louder", "sound"] },
    { id: "volume-down", title: "Turn Volume Down", icon: "🔉", keywords: ["quieter", "sound"] },
    { id: "toggle-mute", title: "Toggle Mute", icon: "🔇", keywords: ["mute", "unmute", "sound", "silence"] },
];

module.exports = { COMMANDS };
