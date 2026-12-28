// System: lock, sleep, restart, empty the Trash and the rest as root-search commands, each run
// through the host's named `System` actions; and quitting or restarting the running apps. The ones
// that end the session, quit every app or delete for good ask first (`Alert.Confirm`, its button red): Enter confirms,
// Esc cancels.
// Each is a command, so it can have an alias and a hotkey (⌘K).

const plugin = require("@bloodtype/plugin");
const { COMMANDS } = require("./actions");
const { quittable, listed, named, percent } = require("./apps");
const status = require("./status");

const SAVE = "Apps with unsaved changes may ask you to save first.";

module.exports = plugin.defineLauncher((ctx) => {
    const System = ctx.GetService("System");
    const Toast = ctx.GetService("Toast");
    const HUD = ctx.GetService("HUD");
    const Preferences = ctx.GetService("Preferences");
    const Alert = ctx.GetService("Alert");
    const Apps = ctx.GetService("Apps");
    const Open = ctx.GetService("Open");

    ctx.AddPreference({
        id: "confirm",
        title: "Confirm before restart, shut down, log out, Empty Trash and quitting all apps",
        type: "checkbox",
        default: true,
    });

    ctx.AddPreference({
        id: "keep",
        title: "Leave these apps open",
        type: "text",
        description: "Quit All Apps skips them. Names as the launcher lists them, with commas between: Music, Messages.",
        default: "",
    });

    /** @param {{ title: string, body: string, button: string }} ask */
    async function agreed(ask) {
        if (Preferences.Get("confirm") === false) return true;
        return Alert.Confirm({ title: ask.title, message: ask.body, primaryAction: { title: ask.button, style: "destructive" } });
    }

    /** @param {string} action @param {string} title */
    function run(action, title) {
        return System.Run(action).then(
            (note) => {
                if (note) Toast.Show(note);
                return { close: true };
            },
            (/** @type {unknown} */ e) => {
                Toast.Show(`${title} failed: ${e}`);
                return undefined;
            },
        );
    }

    const mac = ctx.GetService("Environment").Get().platform === "macos";
    for (const c of COMMANDS) {
        if (c.mac && !mac) continue;
        const title = !mac && c.id === "toggle-night-shift" ? "Toggle Night Light" : c.title;
        ctx.AddCommand({
            id: c.id.replace(":", "-"),
            title,
            subtitle: "System",
            icon: { symbol: c.icon },
            keywords: c.keywords,
            async run() {
                if (c.confirm && !(await agreed(c.confirm))) return undefined;
                return run(c.id, title);
            },
        });
    }

    ctx.AddCommand({
        id: "set-volume",
        title: "Set Volume",
        subtitle: "System",
        icon: { symbol: "volume-2" },
        keywords: ["volume", "sound", "loudness"],
        arguments: [{ name: "percent", placeholder: "0 to 100", required: true }],
        async run(props) {
            const n = percent(props.arguments.percent);
            if (n === null) {
                Toast.Show("Type a volume from 0 to 100");
                return undefined;
            }
            return run(`set-volume:${n}`, "Set Volume");
        },
    });

    /** Every speaker, or every microphone; Enter uses it. @param {{ id: string, title: string, icon: string, input: boolean, keywords: string[] }} of */
    function addDevices(of) {
        ctx.AddView({
            id: of.id,
            title: of.title,
            icon: { symbol: of.icon },
            keywords: of.keywords,
            async render() {
                const none = { icon: { symbol: of.icon }, title: of.input ? "No Microphones" : "No Speakers" };
                try {
                    const all = (await System.SoundDevices()).filter((d) => d.input === of.input);
                    return {
                        kind: "list",
                        placeholder: of.input ? "Search microphones" : "Search speakers",
                        items: all.map((d) => ({
                            id: d.id,
                            title: d.name,
                            icon: { symbol: of.icon },
                            accessories: d.current ? [{ icon: { symbol: "check" }, text: "In use" }] : [],
                            actions: [{ id: "use", title: "Use This Device" }, { kind: "Copy", title: "Copy Name", content: d.name, shortcut: "cmd+shift+c" }],
                        })),
                        emptyView: none,
                    };
                } catch (e) {
                    return { kind: "list", items: [], emptyView: { ...none, description: String(e) } };
                }
            },
            async onAction(_action, id) {
                if (!id) return undefined;
                try {
                    await System.UseSoundDevice(id, of.input);
                } catch (e) {
                    Toast.Show({ style: "failure", title: "Couldn't Switch", message: String(e) });
                    return { reload: true };
                }
                const now = (await System.SoundDevices()).find((d) => d.id === id && d.input === of.input);
                HUD.Show(`${of.input ? "Listening through" : "Playing through"} ${now ? now.name : "that device"}`);
                return { close: true };
            },
        });
    }
    addDevices({ id: "sound-output", title: "Choose Sound Output", icon: "speaker", input: false, keywords: ["speaker", "headphones", "airpods", "audio device"] });
    addDevices({ id: "sound-input", title: "Choose Sound Input", icon: "mic", input: true, keywords: ["microphone", "mic", "audio device"] });

    /** Asks, then quits every app but Finder, Blood Type and `except`. Apps with unsaved changes ask on their own.
     * @param {RunningApp} [except] */
    async function quitAll(except) {
        const apps = quittable(await Apps.Running(), except && except.pid, listed(Preferences.Get("keep")));
        if (!apps.length) {
            Toast.Show("No apps to quit");
            return undefined;
        }
        const title = except ? `Quit every app except ${except.name}?` : "Quit every app?";
        if (!(await agreed({ title, body: `This quits ${named(apps)}. ${SAVE}`, button: "Quit Apps" }))) return undefined;
        const done = await Promise.allSettled(apps.map((a) => Apps.Quit(a.pid)));
        const failed = apps.filter((_, i) => done[i].status === "rejected");
        if (failed.length) Toast.Show(`Couldn't quit ${named(failed)}`);
        return { close: true };
    }

    /** @param {string[]} program */
    const printed = async ([name, ...args]) => (await ctx.GetService("Process").Run(name, args)).stdout;

    async function monitor() {
        const apps = mac ? ["/System/Applications/Utilities/Activity Monitor.app"] : ["org.kde.plasma-systemmonitor", "io.missioncenter.MissionCenter", "org.gnome.SystemMonitor"];
        for (const app of apps) {
            try {
                if (mac) await Open.Path(app);
                else if ((await ctx.GetService("Process").Run("gtk-launch", [app])).status) continue;
                return { close: true };
            } catch {
                // The next one, if this one isn't here.
            }
        }
        Toast.Show("No system monitor is installed");
        return undefined;
    }

    ctx.AddWidget({
        id: "battery",
        title: "Battery",
        description: mac ? "How full it is, and the time left." : "How full it is, or your wireless mouse's on a computer without one.",
        icon: { symbol: "battery-full" },
        every: "1m",
        render: async () => status.batteryCard(status.battery(await printed(mac ? status.MAC_POWER : status.LINUX_POWER))),
    });

    ctx.AddWidget({
        id: "use",
        title: mac ? "This Mac" : "This Computer",
        description: "The room left on the disk, and how much memory is in use.",
        icon: { symbol: mac ? "laptop" : "monitor" },
        every: "1m",
        render: async () => ({ ...status.useCard(status.use(await printed(mac ? status.MAC_USE : status.LINUX_USE), mac)), actions: [{ id: "monitor", title: mac ? "Open Activity Monitor" : "Open System Monitor" }] }),
        onAction: monitor,
    });

    ctx.AddCommand({
        id: "quit-all",
        title: "Quit All Apps",
        subtitle: "System",
        icon: { symbol: "circle-x" },
        keywords: ["close all", "exit"],
        run: () => quitAll(),
    });

    ctx.AddCommand({
        id: "quit-others",
        title: "Quit All Apps Except Frontmost",
        subtitle: "System",
        icon: { symbol: "circle-x" },
        keywords: ["quit others", "close all", "exit"],
        async run() {
            const front = await Apps.Frontmost();
            if (front) return quitAll(front);
            // Without knowing which to keep, it would quit the one in use.
            Toast.Show("No app is in front");
            return undefined;
        },
    });

    ctx.AddCommand({
        id: "restart-frontmost",
        title: "Restart Frontmost App",
        subtitle: "System",
        icon: { symbol: "refresh-cw" },
        keywords: ["relaunch", "reopen", "quit"],
        async run() {
            const front = await Apps.Frontmost();
            if (!front) {
                Toast.Show("No app is in front");
                return undefined;
            }
            // The window list knows the path where the app in front alone doesn't.
            const app = front.path ? front : (await Apps.Running()).find((a) => a.pid === front.pid);
            if (!app || !app.path) {
                Toast.Show(`Can't tell where ${front.name} is installed, so it wasn't quit`);
                return undefined;
            }
            await Apps.Quit(app.pid);
            // It may stop to ask about unsaved changes: 20 seconds to answer, then it is left alone.
            for (let i = 0; i < 80; i++) {
                await new Promise((done) => setTimeout(() => done(undefined), 250));
                if ((await Apps.Running()).some((a) => a.pid === app.pid)) continue;
                await Open.Path(app.path);
                return { close: true };
            }
            Toast.Show(`${app.name} is still open`);
            return undefined;
        },
    });
});
