// What Focus asks the computer beyond Blood Type's services: which app is in front, hiding one, and a
// browser's front tab. macOS answers through `osascript`, Linux through `kdotool` on Plasma or
// `xdotool` on X11. Values go in as arguments, never into a script's text.

/** @typedef {{ name: string, key?: string, pid: number }} Seen An app in front. */

// NSWorkspace and NSRunningApplication answer any program: unlike System Events, no permission question.
const FRONT = `ObjC.import("AppKit"); function run() {
  const a = $.NSWorkspace.sharedWorkspace.frontmostApplication;
  return [a.processIdentifier, a.bundleIdentifier.js || "", a.localizedName.js || ""].join("\\n");
}`;
const HIDE = `ObjC.import("AppKit"); function run(argv) {
  const a = $.NSRunningApplication.runningApplicationWithProcessIdentifier(Number(argv[0]));
  return a.isNil() ? false : a.hide;
}`;

/** How each browser's AppleScript names its front tab, by bundle id. Firefox has none.
 * @type {Record<string, "current tab" | "active tab">} */
const BROWSERS = {
    "com.apple.Safari": "current tab", "com.apple.SafariTechnologyPreview": "current tab",
    "com.google.Chrome": "active tab", "com.google.Chrome.beta": "active tab", "com.google.Chrome.dev": "active tab", "com.google.Chrome.canary": "active tab",
    "org.chromium.Chromium": "active tab", "com.brave.Browser": "active tab", "com.microsoft.edgemac": "active tab", "com.vivaldi.Vivaldi": "active tab",
    "com.brave.Browser.beta": "active tab", "com.brave.Browser.nightly": "active tab", "com.vivaldi.Vivaldi.snapshot": "active tab",
    "com.microsoft.edgemac.Beta": "active tab", "com.microsoft.edgemac.Dev": "active tab", "com.microsoft.edgemac.Canary": "active tab",
    "com.operasoftware.Opera": "active tab", "com.operasoftware.OperaGX": "active tab", "com.operasoftware.OperaAir": "active tab",
    "company.thebrowser.Browser": "active tab", "company.thebrowser.dia": "active tab", "ai.perplexity.comet": "active tab",
    "com.ardia.browser": "active tab", "net.imput.helium": "active tab", "org.chromium.Thorium": "active tab",
};

/** Browsers by the names Linux windows and people use, to let them through when only websites are allowed. */
const BROWSER_NAMES = /^(safari|firefox|zen|google chrome|google-chrome|chrome|chromium|chromium-browser|brave|brave browser|brave-browser|microsoft edge|microsoft-edge|vivaldi|vivaldi-stable|opera|opera gx|opera air|arc|ardia|librewolf|waterfox|floorp|orion|dia|comet|helium|thorium|thorium browser|yandex|yandex-browser)$/i;

/** @param {{ name: string, key?: string }} app */
const isBrowser = (app) => (app.key || "") in BROWSERS || BROWSER_NAMES.test(app.name);

/** @param {ProcessService} Process @param {"macos" | "linux"} platform */
function computer(Process, platform) {
    /** The Linux tool that answered last. */
    let tool = "kdotool";

    /** @param {string[]} args @returns {Promise<string>} */
    async function osascript(args) {
        const r = await Process.Run("osascript", args, { timeout: 10 });
        if (r.status !== 0) throw new Error(r.stderr.trim());
        return r.stdout.replace(/\n$/, "");
    }
    /** @param {string[]} args @returns {Promise<string>} */
    async function windowTool(args) {
        for (const t of tool === "kdotool" ? ["kdotool", "xdotool"] : ["xdotool", "kdotool"]) {
            try {
                const r = await Process.Run(t, args, { timeout: 5 });
                if (r.status !== 0) continue;
                tool = t;
                return r.stdout.trim();
            } catch (e) {
                // Not installed: the other may be.
            }
        }
        throw new Error("Seeing which app is in front needs kdotool on KDE Plasma (run Set Up Linux Tools), or xdotool on X11");
    }

    return {
        /** @returns {Promise<Seen>} */
        async front() {
            if (platform === "macos") {
                const [pid, key, name] = (await osascript(["-l", "JavaScript", "-e", FRONT])).split("\n");
                return { pid: Number(pid), key, name };
            }
            const pid = Number((await windowTool(["getactivewindow", "getwindowpid"])).split("\n").pop());
            const name = (await windowTool(["getactivewindow", "getwindowclassname"])).split("\n").pop() || "";
            return { pid, key: name, name };
        },
        /** @param {number} pid On Linux the window in front is minimized, which is that app's. */
        async hide(pid) {
            if (platform === "macos") await osascript(["-l", "JavaScript", "-e", HIDE, String(pid)]);
            else await windowTool(["getactivewindow", "windowminimize"]);
        },
        /** The front tab's address, `""` for a window with none. @param {string} browser One of BROWSERS. */
        address(browser) {
            return osascript(["-e", `if application id "${browser}" is running then
tell application id "${browser}"
if (count of windows) is 0 then return ""
return URL of ${BROWSERS[browser]} of front window
end tell
end if`]);
        },
        /** Sends the front tab somewhere. @param {string} browser @param {string} url */
        async send(browser, url) {
            await osascript(["-e", `on run argv
tell application id "${browser}" to set URL of ${BROWSERS[browser]} of front window to item 1 of argv
end run`, url]);
        },
    };
}

module.exports = { computer, BROWSERS, isBrowser };
