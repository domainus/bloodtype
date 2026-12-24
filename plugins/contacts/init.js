// Contacts: Search Contacts and Create Contact, after Raycast's
// (https://manual.raycast.com/search-bar). The address book is read when the list opens and not
// before, and nothing of it is stored, logged or said in a toast: those can be read from outside.

const plugin = require("@bloodtype/plugin");
const people = require("./people");

const PRIVACY = "x-apple.systempreferences:com.apple.preference.security?Privacy_Contacts";

module.exports = plugin.defineLauncher((ctx) => {
    const Contacts = ctx.GetService("Contacts");
    const Toast = ctx.GetService("Toast");

    /** What shows without access. @param {ContactsAccess} access @returns {ViewData} */
    function closed(access) {
        if (access === "unsupported") return { kind: "list", emptyView: { icon: { symbol: "contact" }, title: "Not on Linux", description: "Linux desktops share no address book Blood Type could read." } };
        return {
            kind: "list",
            emptyView: {
                icon: { symbol: "contact" }, title: "Can't Read Your Contacts", description: "Allow it in System Settings → Privacy & Security → Contacts.",
                actions: [{ kind: "Open", title: "Open Privacy Settings", target: PRIVACY }],
            },
        };
    }

    ctx.AddView({
        id: "search",
        title: "Search Contacts",
        subtitle: "Contacts",
        icon: { symbol: "contact" },
        keywords: ["people", "address book", "phone", "call", "email", "message"],
        async render() {
            // Opening the view is what may ask for access.
            const access = await Contacts.RequestAccess();
            if (access !== "granted") return closed(access);
            const all = await Contacts.List();
            return {
                kind: "list",
                placeholder: "Search contacts",
                items: all.map((c) => ({
                    id: c.id,
                    title: c.name,
                    subtitle: c.company && c.company !== c.name ? c.company : undefined,
                    icon: { symbol: c.company === c.name ? "building-2" : "circle-user" },
                    keywords: people.keywords(c),
                    detail: `## ${c.name.replace(/[\\`*_[\]<>#]/g, "\\$&")}`,
                    metadata: people.facts(c),
                    actions: people.actions(c),
                })),
                actions: [{ kind: "Push", view: "create", title: "Create Contact", shortcut: "cmd+n" }],
                emptyView: { icon: { symbol: "contact" }, title: "No Contacts", actions: [{ kind: "Push", view: "create", title: "Create Contact" }] },
            };
        },
    });

    /** What the form showed last. */
    const NEW = { phone: 1, email: 1, url: 1 };
    let shown = NEW;
    /** @type {Record<string, string>} */
    let errors = {};
    /** Whether the next render is the open form's own. */
    let again = false;

    ctx.AddView({
        id: "create",
        title: "Create Contact",
        subtitle: "Contacts",
        icon: { symbol: "user-plus" },
        keywords: ["new contact", "add person", "address book"],
        async render() {
            const access = await Contacts.RequestAccess();
            if (access !== "granted") return closed(access);
            if (!again) {
                shown = NEW;
                errors = {};
            }
            again = false;
            return { kind: "form", title: "Create Contact", fields: people.fields(shown, errors), actions: [{ id: "create", title: "Create Contact" }] };
        },
        // Filling the last phone, email or URL in brings a field for the next.
        onChange(_field, values) {
            const next = people.counts(values);
            if (next.phone <= shown.phone && next.email <= shown.email && next.url <= shown.url) return undefined;
            shown = { phone: Math.max(next.phone, shown.phone), email: Math.max(next.email, shown.email), url: Math.max(next.url, shown.url) };
            errors = {};
            again = true;
            return { reload: true };
        },
        async onSubmit(values) {
            const made = people.draft(values);
            if (Object.keys(made.errors).length) {
                errors = made.errors;
                again = true;
                return { reload: true };
            }
            await Contacts.Create(made.contact);
            Toast.Show("Contact created");
            return { pop: true };
        },
    });
});
