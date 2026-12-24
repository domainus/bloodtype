// What a contact offers, and what Create Contact makes of what was typed. Pure.

/** The kinds of entry the form takes several of: its fields' ids, and the labels Contacts knows. */
const KINDS = /** @type {const} */ ({
    phone: { title: "Phone", labels: ["mobile", "home", "work", "main", "other"], hint: "+1 555 0100" },
    email: { title: "Email", labels: ["home", "work", "other"], hint: "name@example.com" },
    url: { title: "URL", labels: ["home", "work", "other"], hint: "example.com" },
});
/** @typedef {keyof typeof KINDS} Kind */
/** @type {Kind[]} */
const ORDER = ["phone", "email", "url"];
const PLACE = /** @type {const} */ (["street", "city", "state", "postcode", "country"]);

/** A number as a link dials it: no spaces, brackets or letters. @param {string} number */
const dialled = (number) => number.replace(/[^\d+*#,;]/g, "");
// Nothing in an address can start the link's own parts (`?bcc=…`).
/** @param {string} address */
const mailto = (address) => `mailto:${encodeURIComponent(address).replace(/%40/g, "@")}`;
/** @param {string} url */
const web = (url) => (/^https?:\/\//i.test(url) ? url : `https://${url}`);

/** @param {string} text */
const oneLine = (text) => text.replace(/\s*\n\s*/g, ", ");

/** "Mobile", or what it is when it has no label. @param {LabeledValue} v @param {string} what */
const label = (v, what) => (v.label ? v.label[0].toUpperCase() + v.label.slice(1) : what);

/** One action for each of `all`; the chord is the first's.
 * @param {LabeledValue[]} all @param {string | undefined} chord @param {(v: LabeledValue) => ActionSpec} make @returns {ActionSpec[]} */
const each = (all, chord, make) => all.map((v, i) => ({ ...make(v), shortcut: i ? undefined : chord }));

/** Every way to reach a contact and everything to copy, ↵ opening it in Contacts. @param {Contact} c @returns {(ActionSpec | ActionSection)[]} */
function actions(c) {
    const numbers = c.phones.filter((p) => dialled(p.value));
    const lines = c.addresses.map((a) => ({ ...a, value: oneLine(a.value) }));
    /** @type {(verb: string, what: string, symbol: string, target: (value: string) => string) => (v: LabeledValue) => ActionSpec} */
    const open = (verb, what, symbol, target) => (v) => ({ kind: "Open", title: `${verb} ${label(v, what)}: ${v.value}`, icon: { symbol }, target: target(v.value) });
    /** @type {(what: string) => (v: LabeledValue) => ActionSpec} */
    const copy = (what) => (v) => ({ kind: "Copy", title: `Copy ${label(v, what)}: ${v.value}`, content: v.value });
    /** @type {ActionSection[]} */
    const groups = [
        // Contacts' own ids; anything else isn't one to put in a link.
        { section: "", actions: /^[\w:-]+$/.test(c.id) ? [{ kind: "Open", title: "Open in Contacts", icon: { symbol: "contact" }, target: `addressbook://${c.id}` }] : [] },
        {
            section: "Reach",
            actions: [
                ...each(numbers, "cmd+shift+p", open("Call", "Phone", "phone", (v) => `tel:${dialled(v)}`)),
                ...each(numbers, "cmd+shift+m", open("Message", "Phone", "message-circle", (v) => `sms:${dialled(v)}`)),
                ...each(c.emails, "cmd+shift+e", open("Email", "Email", "mail", mailto)),
                ...each(c.urls, undefined, open("Open", "URL", "globe", web)),
            ],
        },
        {
            section: "Copy",
            actions: [
                { kind: "Copy", title: "Copy Name", content: c.name, shortcut: "cmd+shift+c" },
                ...each(c.phones, "cmd+alt+p", copy("Phone")), ...each(c.emails, "cmd+alt+e", copy("Email")), ...each(c.urls, undefined, copy("URL")), ...each(lines, "cmd+alt+a", copy("Address")),
            ],
        },
    ];
    return groups.filter((g) => g.actions.length > 0);
}

/** @param {Contact} c @returns {MetadataItem[]} */
function facts(c) {
    /** @type {MetadataItem[]} */
    const work = [["Nickname", c.nickname], ["Company", c.company], ["Job Title", c.jobTitle]].filter(([, text]) => text).map(([title, text]) => ({ title, text }));
    return [
        ...work,
        ...c.phones.map((v) => ({ title: label(v, "Phone"), text: v.value, icon: { symbol: "phone" } })),
        ...c.emails.map((v) => ({ title: label(v, "Email"), text: v.value, icon: { symbol: "mail" } })),
        ...c.urls.map((v) => /** @type {MetadataItem} */ ({ type: "link", title: label(v, "URL"), text: v.value, url: web(v.value) })),
        ...c.addresses.map((v) => ({ title: label(v, "Address"), text: oneLine(v.value), icon: { symbol: "map-pin" } })),
    ];
}

/** Found by anything on the card; a number also without its spaces. @param {Contact} c */
const keywords = (c) => [c.nickname, c.company, c.jobTitle, ...c.phones.flatMap((p) => [p.value, dialled(p.value)]), ...c.emails.map((e) => e.value)].filter((k) => !!k);

/** The new contact the form's values make, or what is wrong with which field.
 * @param {Record<string, string | boolean | string[] | null>} values @returns {{ contact: ContactDraft, errors: Record<string, string> }} */
function draft(values) {
    /** @param {string} id */
    const text = (id) => String(values[id] ?? "").trim();
    /** @type {Record<string, string>} */
    const errors = {};
    /** @type {Record<Kind, LabeledValue[]>} */
    const all = { phone: [], email: [], url: [] };
    for (const kind of ORDER) {
        for (let i = 0; `${kind}${i}` in values; i++) {
            const id = `${kind}${i}`, value = text(id);
            if (!value) continue;
            if (kind === "phone" && !/\d/.test(value)) errors[id] = "A phone number has digits";
            if (kind === "email" && !/^[^\s@<>,;]+@[^\s@<>,;]+\.[^\s@<>,;.]+$/.test(value)) errors[id] = "This isn't an email address";
            if (kind === "url" && !/^(https?:\/\/)?[^\s/?#:@.]+(\.[^\s/?#:@.]+)+(:\d+)?([/?#]\S*)?$/i.test(value)) errors[id] = "This isn't a web address";
            all[kind].push({ label: text(`${id}Label`) || "other", value: kind === "url" ? web(value) : value });
        }
    }
    const address = Object.fromEntries(PLACE.map((part) => [part, text(part)]));
    const contact = {
        firstName: text("firstName"), lastName: text("lastName"), company: text("company"), jobTitle: text("jobTitle"),
        phones: all.phone, emails: all.email, urls: all.url,
        addresses: PLACE.some((part) => address[part]) ? [{ label: text("addressLabel") || "home", ...address }] : [],
    };
    if (!contact.firstName && !contact.lastName && !contact.company) errors.firstName = "Give a name or a company";
    return { contact, errors };
}

/** How many entries of each kind the form shows: one more than are filled in.
 * @param {Record<string, unknown>} values @returns {Record<Kind, number>} */
function counts(values) {
    /** @param {Kind} kind */
    const of = (kind) => {
        let last = 0;
        for (let i = 0; `${kind}${i}` in values; i++) if (String(values[`${kind}${i}`] ?? "").trim()) last = i + 1;
        return last + 1;
    };
    return { phone: of("phone"), email: of("email"), url: of("url") };
}

/** @param {Record<Kind, number>} shown @param {Record<string, string>} errors @returns {FormField[]} */
function fields(shown, errors) {
    /** @param {string} id @param {string} title @param {string} [placeholder] @returns {FormField} */
    const line = (id, title, placeholder) => ({ id, title, type: "text", placeholder, error: errors[id] });
    return [
        line("firstName", "First Name"), line("lastName", "Last Name"), line("company", "Company"), line("jobTitle", "Job Title"),
        ...ORDER.flatMap((kind) => [
            /** @type {FormField} */ ({ id: `${kind}Line`, type: "separator" }),
            ...Array.from({ length: shown[kind] }, (_, i) => [
                line(`${kind}${i}`, i ? `${KINDS[kind].title} ${i + 1}` : KINDS[kind].title, KINDS[kind].hint),
                /** @type {FormField} */ ({ id: `${kind}${i}Label`, title: "Label", type: "dropdown", options: [...KINDS[kind].labels], value: KINDS[kind].labels[0] }),
            ]).flat(),
        ]),
        { id: "addressLine", type: "separator" },
        line("street", "Street"), line("city", "City"), line("state", "State"), line("postcode", "Postal Code"), line("country", "Country"),
        { id: "addressLabel", title: "Label", type: "dropdown", options: ["home", "work", "other"], value: "home" },
    ];
}

module.exports = { actions, facts, keywords, draft, counts, fields };
