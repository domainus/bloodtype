// Connect iCloud: which account Blood Type reads calendars and contacts from on Linux. The app does the
// reading (app/icloud.blood); this keeps the account in the store and its password in the keyring. On
// macOS the Calendar and Contacts apps have both already.

const plugin = require("@bloodtype/plugin");

const ICON = { symbol: "cloud", tint: "blue" };
/** Where Apple makes passwords for one app; the account's own is refused. */
const PASSWORDS = "https://account.apple.com/account/manage/section/security";
const ASK = '<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/></d:prop></d:propfind>';

/** @typedef {{ user: string, calendars: boolean, contacts: boolean, since: number }} Account */

/** UTF-8 as Base64. The runtime has no `btoa`. @param {string} text */
function base64(text) {
    const letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const bytes = [...encodeURIComponent(text).matchAll(/%(..)|(.)/g)].map((m) => (m[1] ? parseInt(m[1], 16) : m[2].charCodeAt(0)));
    let out = "";
    for (let i = 0; i < bytes.length; i += 3) {
        const [a, b, c] = [bytes[i], bytes[i + 1], bytes[i + 2]];
        out += letters[a >> 2] + letters[((a & 3) << 4) | ((b || 0) >> 4)];
        out += (b === undefined ? "=" : letters[((b & 15) << 2) | ((c || 0) >> 6)]) + (c === undefined ? "=" : letters[c & 63]);
    }
    return out;
}

/** The password as Apple writes it, however it was pasted; "" when it can't be one. @param {string} typed */
function appPassword(typed) {
    const letters = typed.toLowerCase().replace(/[\s\u2010-\u2015-]/g, "");
    return /^[a-z]{16}$/.test(letters) ? /** @type {RegExpMatchArray} */ (letters.match(/.{4}/g)).join("-") : "";
}

/** What is wrong with what was typed, by field. @param {Record<string, any>} v @param {string} user @param {string} password */
function wrong(v, user, password) {
    /** @type {Record<string, string>} */
    const errors = {};
    // Phone numbers sign in too.
    if (!/^\S+@\S+$/.test(user) && !/^\+?[\d ()-]{6,}$/.test(user)) errors.user = "The email address or phone number you sign in to Apple with";
    if (!password) errors.password = "Not your own password: the 16 letters Apple made for this app";
    if (!v.calendars && !v.contacts) errors.contacts = "Pick at least one";
    return errors;
}

/** How many of the calendars are iCloud's. One that stands for a failure throws. @param {CalendarInfo[]} all */
function icloudOnly(all) {
    const failed = all.find((c) => c.id === "icloud");
    if (failed) throw new Error(failed.source);
    return all.filter((c) => c.source.startsWith("iCloud")).length;
}

/** What each half is, and where it shows. */
const PARTS = /** @type {const} */ ([
    { id: "calendars", title: "Calendars", one: "calendar", symbol: "calendar", where: "My Schedule", action: "plugin:my-schedule.schedule" },
    { id: "contacts", title: "Contacts", one: "contact", symbol: "contact", where: "Search Contacts", action: "plugin:contacts.search" },
]);

module.exports = plugin.defineLauncher((ctx) => {
    const environment = ctx.GetService("Environment").Get();
    if (environment.platform !== "linux") return;
    const Store = ctx.GetService("Store");
    const Secrets = ctx.GetService("Secrets");
    const Http = ctx.GetService("Http");
    const Toast = ctx.GetService("Toast");
    const Process = ctx.GetService("Process");
    const Alert = ctx.GetService("Alert");
    const Open = ctx.GetService("Open");
    const HUD = ctx.GetService("HUD");
    const BloodType = ctx.GetService("BloodType");

    /** @returns {Account | undefined} */
    const account = () => Store.Get("account");
    /** What was typed, to show again beside what is wrong with it. Never the password. */
    let typed = { user: "", calendars: true, contacts: true };
    /** @type {Record<string, string>} */
    let errors = {};
    /** What each half held when it was last looked at, or why it can't be read. @type {Record<string, string>} */
    let found = {};

    /** Why iCloud doesn't take the password, or "". @param {string} user @param {string} password */
    async function refusal(user, password) {
        const r = await Http.Fetch("https://caldav.icloud.com/", { method: "PROPFIND", headers: { Authorization: `Basic ${base64(`${user}:${password}`)}`, Depth: "0", "Content-Type": "application/xml; charset=utf-8" }, body: ASK });
        if (r.status === 207) return "";
        return r.status === 401 || r.status === 403 ? "Apple refused this account and password together. Check both, or make a new password" : `iCloud answered ${r.status}. Try again in a while`;
    }

    async function forget() {
        Store.Delete("account");
        found = {};
        // The calendars kept so that My Schedule opens at once.
        await Process.Run("/bin/sh", ["-c", '[ ! -d "$1" ] || rm -r -- "$1"', "sh", `${environment.supportPath}/calendars`]);
        await Secrets.Delete("password");
    }

    /** Counts what is there, which is also the proof that it can be read. @param {Account} on */
    async function look(on) {
        const count = async (/** @type {typeof PARTS[number]} */ part) => {
            if (!on[part.id]) return;
            try {
                const n = part.id === "contacts"
                    ? (await ctx.GetService("Contacts").List()).length
                    : icloudOnly(await ctx.GetService("Calendar").Calendars());
                found[part.id] = `${n} ${part.one}${n === 1 ? "" : "s"}`;
            } catch (e) {
                found[part.id] = `! ${e.message}`;
            }
        };
        await Promise.all(PARTS.filter((p) => !found[p.id]).map(count));
    }

    /** The first step: what this does, and where Apple makes the password. @returns {ViewData} */
    const intro = () => ({
        kind: "list",
        placeholder: "Connect iCloud",
        header: { title: "Connect iCloud", body: "Your calendars and contacts, read straight from Apple and never changed. Takes two minutes." },
        items: [
            {
                id: "make", title: "1. Make an app password", subtitle: "Sign in to Apple → App-Specific Passwords → + → name it Blood Type",
                icon: { symbol: "key-round", tint: "orange" }, actions: [{ id: "make", title: "Open Apple's Page" }],
            },
            {
                id: "enter", title: "2. Paste it here", subtitle: "With the email address of your Apple Account",
                icon: { symbol: "clipboard-paste", tint: "blue" }, actions: [{ id: "enter", title: "Enter the Password" }],
            },
        ],
    });

    /** @returns {ViewData} */
    const form = () => ({
        kind: "form",
        title: "Connect iCloud",
        fields: [
            { id: "user", type: "text", title: "Apple Account", placeholder: "name@example.com", value: typed.user, error: errors.user },
            { id: "password", type: "password", title: "App Password", placeholder: "xxxx-xxxx-xxxx-xxxx", error: errors.password, info: "Made by Apple for this app. It is kept in the system's keyring" },
            { id: "calendars", type: "checkbox", title: "Show", placeholder: "Calendars", value: typed.calendars },
            { id: "contacts", type: "checkbox", title: "", placeholder: "Contacts", value: typed.contacts, error: errors.contacts },
        ],
        actions: [{ id: "connect", title: "Connect" }, { id: "make", title: "Make an App Password", shortcut: "cmd+o" }, { id: "intro", title: "Show the Steps" }],
    });

    /** @param {Account} on @returns {ViewData} */
    const connected = (on) => ({
        kind: "list",
        header: { title: "iCloud Is Connected", body: on.user },
        items: PARTS.map((part) => {
            const said = found[part.id] || "";
            const failed = said.startsWith("! ");
            /** @type {ActionSpec[]} */
            const first = !on[part.id] ? [] : failed ? [{ id: "again", title: "Try Again" }] : [{ id: "open", title: `Open ${part.where}` }];
            return {
                id: part.id,
                title: part.title,
                subtitle: !on[part.id] ? "Off" : failed ? said.slice(2) : `In ${part.where}`,
                icon: { symbol: failed && on[part.id] ? "circle-alert" : part.symbol, tint: !on[part.id] ? "secondaryText" : failed ? "orange" : "green" },
                accessories: on[part.id] && !failed ? [{ text: said }] : [],
                actions: [
                    ...first,
                    { id: "toggle", title: on[part.id] ? `Turn ${part.title} Off` : `Turn ${part.title} On` },
                    { id: "change", title: "Enter Another Password", shortcut: "cmd+e" },
                    { id: "forget", title: "Disconnect iCloud", style: "destructive", shortcut: "ctrl+x" },
                ],
            };
        }),
    });

    /** The user is at the form: the next look goes straight there. @param {boolean} on */
    const atForm = (on) => (on ? Store.Set("form", true) : Store.Delete("form"));

    /** What each action does. @type {Record<string, (id: string | null, on: Account | undefined) => Promise<Nav>>} */
    const does = {
        async make() {
            atForm(true);
            await Open.Url(PASSWORDS);
            HUD.Show("Make the password, copy it, then open Connect iCloud again");
            return { close: true };
        },
        async enter() {
            atForm(true);
            return { reload: true };
        },
        async intro() {
            atForm(false);
            return { reload: true };
        },
        async change(_id, on) {
            if (on) typed = { user: on.user, calendars: on.calendars, contacts: on.contacts };
            atForm(true);
            return { reload: true };
        },
        async again(id, on) {
            if (on && id) {
                delete found[id];
                Store.Set("account", { ...on, since: Date.now() });
            }
            return { reload: true };
        },
        async open(id) {
            const part = PARTS.find((p) => p.id === id);
            if (part) await BloodType.Run("run", { action: part.action });
            return {};
        },
        async toggle(id, on) {
            if (on && (id === "calendars" || id === "contacts")) Store.Set("account", { ...on, [id]: !on[id] });
            return { reload: true };
        },
        async forget(_id, on) {
            if (on && (await Alert.Confirm({ title: "Disconnect iCloud?", message: "Its calendars and contacts leave Blood Type. Nothing changes in iCloud.", primaryAction: { title: "Disconnect", style: "destructive" } }))) await forget();
            return { reload: true };
        },
    };

    ctx.AddView({
        id: "connect",
        title: "Connect iCloud",
        icon: ICON,
        keywords: ["apple", "calendar", "contacts", "caldav", "carddav", "account", "sign in", "disconnect", "setup"],
        async render() {
            if (Store.Get("form")) return form();
            const on = account();
            if (!on) return intro();
            await look(on);
            return connected(on);
        },
        async onSubmit(values) {
            typed = { user: String(values.user || "").trim(), calendars: !!values.calendars, contacts: !!values.contacts };
            const password = appPassword(String(values.password || ""));
            errors = wrong(values, typed.user, password);
            if (Object.keys(errors).length) return { reload: true };
            Toast.Show({ id: "icloud", style: "animated", title: "Asking iCloud…" });
            let why = await refusal(typed.user, password).catch(() => "iCloud can't be reached. Are you online?");
            if (!why) {
                await forget().catch(() => undefined);
                why = await Secrets.Set("password", password).then(() => "", (e) => `The keyring didn't save it: ${e.message}`);
            }
            if (why) {
                errors = { password: why };
                Toast.Show({ id: "icloud", style: "failure", title: "Not Connected" });
                return { reload: true };
            }
            Store.Set("account", { ...typed, since: Date.now() });
            atForm(false);
            Toast.Show({ id: "icloud", style: "success", title: "iCloud Connected" });
            return { reload: true };
        },
        async onAction(action, id) {
            errors = {};
            return does[action] ? does[action](id, account()) : { reload: true };
        },
    });
});
