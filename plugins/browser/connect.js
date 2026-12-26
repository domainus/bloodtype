// Connect a Browser: which browsers may start Blood Type's host, and how to load the extension
// (docs/browser.md). Nothing is written until a browser is picked here.

/** @typedef {{ id: string, name: string, installed: boolean, added: boolean, allow?: string }} Known */
/** @typedef {{ on: boolean, browsers: Known[], live: string[], in_use: string[], extension: string }} Report */

const isFirefox = (/** @type {Known} */ k) => /^(firefox|zen|librewolf)/.test(k.id);

/** What to do in the browser once it is added. @param {Known} k @param {string} folder */
function steps(k, folder) {
    const first = k.allow
        ? `This browser is a Flatpak: its sandbox keeps it from starting Blood Type. To let it, run this once in a terminal, then restart the browser:\n\n\`\`\`\n${k.allow}\n\`\`\`\n\n**This opens the sandbox:** the browser, and anything that breaks into it, can then run programs as you. A browser that is no Flatpak doesn't need it.\n\n`
        : "";
    const load = isFirefox(k)
        ? "1. Open `about:debugging#/runtime/this-firefox`.\n2. Choose **Load Temporary Add-on…** and pick `manifest.json` in the extension's folder.\n3. In `about:addons`, allow the add-on to use the sites you want.\n\nFirefox forgets a temporary add-on when it quits, because this one isn't signed by Mozilla."
        : "1. Open `chrome://extensions` and turn on **Developer mode**.\n2. Choose **Load unpacked** and pick the extension's folder.";
    return `# ${k.name}\n\n${first}${load}\n\nThe folder is \`${folder}\`.\n\nThe extension's button in the browser says when it is connected.`;
}

/** @param {Report} r @returns {ViewData} */
function list(r) {
    /** @type {ActionSpec} */
    const stop = { id: "stop", title: "Stop Using Every Tab", shortcut: "ctrl+x", style: "destructive" };
    const added = r.browsers.filter((k) => k.added);
    // A browser gives its own name: `Brave` for Brave Browser. Some give another's (`Google Chrome`).
    const goesBy = (/** @type {Known} */ k) => r.live.some((n) => n && k.name.startsWith(n));
    const stray = r.live.some((n) => n && !added.some((k) => k.name.startsWith(n)));
    const row = (/** @type {Known} */ k) => {
        const live = k.added && (goesBy(k) || (stray && added.filter((o) => !goesBy(o)).length === 1));
        /** @type {ActionSpec} */
        const how = { kind: "Push", title: "Show the Steps", view: "connect-steps", props: { id: k.id } };
        return {
            id: k.id,
            title: k.name,
            icon: { symbol: "globe" },
            accessories: [{ text: live ? "Connected" : k.added ? "Load the extension" : "" }].filter((a) => a.text),
            actions: /** @type {ActionSpec[]} */ (k.added
                ? [how, { id: "disconnect", title: "Disconnect", style: "destructive" }]
                : [{ id: "connect", title: "Connect" }]),
        };
    };
    const shown = r.browsers.filter((k) => k.installed || k.added);
    return {
        kind: "list",
        placeholder: "Search browsers",
        sections: [
            {
                title: "Web Pages",
                items: [{
                    id: "pages",
                    title: r.on ? "Quick AI and plugins may ask for pages" : "Web pages are off",
                    subtitle: r.in_use.length ? `In use: ${r.in_use.join(", ")}` : r.on ? "Each use asks you first" : "Nothing can ask for a page",
                    icon: { symbol: r.on ? "eye" : "eye-off" },
                    actions: r.on ? [{ id: "off", title: "Turn Off" }, ...(r.in_use.length ? [stop] : [])] : [{ id: "on", title: "Turn On…" }],
                }],
            },
            { title: "Browsers", items: shown.map(row) },
        ],
        emptyView: { icon: { symbol: "globe" }, title: "No Browser Found", description: "Chromium browsers and Firefox can be connected. Safari can't." },
    };
}

/** @param {LauncherContext} ctx @param {boolean} mac */
function add(ctx, mac) {
    const BloodType = ctx.GetService("BloodType");
    const Toast = ctx.GetService("Toast");
    // These commands are for Blood Type's own plugins, so the types that others see leave them out.
    const run = (/** @type {string} */ name, /** @type {object} */ args = {}) => /** @type {Promise<any>} */ (BloodType.Run(/** @type {any} */ (name), /** @type {any} */ (args)));
    /** @returns {Promise<Report>} */
    const report = () => run("browser.status");

    ctx.AddView({
        id: "connect",
        title: "Connect a Browser",
        icon: { symbol: "globe" },
        keywords: ["browser", "extension", "web page", "tabs", "chrome", "firefox", "disconnect"],
        render: async () => list(await report()),
        async onAction(action, id) {
            try {
                if (action === "connect") {
                    await run("browser.connect", { browser: id });
                    return { push: "connect-steps", props: { id } };
                }
                if (action === "disconnect") await run("browser.disconnect", { browser: id });
                else await run(`browser.${action}`);
            } catch (e) {
                Toast.Show({ style: "failure", title: e instanceof Error ? e.message : String(e) });
            }
            return { reload: true };
        },
    });

    ctx.AddView({
        id: "connect-steps",
        title: "Load the Extension",
        hidden: true,
        async render(props) {
            const r = await report();
            const k = r.browsers.find((x) => x.id === props.id);
            if (!k) return { kind: "detail", markdown: "That browser isn't here any more." };
            return {
                kind: "detail",
                title: k.name,
                markdown: steps(k, r.extension),
                actions: [
                    { kind: "Copy", title: "Copy the Address to Open", content: isFirefox(k) ? "about:debugging#/runtime/this-firefox" : "chrome://extensions" },
                    { kind: "Open", title: mac ? "Show the Extension in Finder" : "Show the Extension's Folder", target: r.extension },
                    { kind: "Copy", title: "Copy the Folder's Path", content: r.extension },
                    .../** @type {ActionSpec[]} */ (k.allow ? [{ kind: "Copy", title: "Copy the Flatpak Command", content: k.allow }] : []),
                ],
            };
        },
    });
}

module.exports = { add, list, steps };
