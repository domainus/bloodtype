// The two forms on an entry: its name, and its text.

const fmt = require("./format");

/** @typedef {import("./history").Entry} Entry */

/** @param {LauncherContext} ctx @param {() => Entry[]} load @param {(entries: Entry[]) => Promise<void>} save */
module.exports = function forms(ctx, load, save) {
    /** @param {{ id: string }} props @param {(e: Entry) => void} change @returns {Promise<Nav>} */
    async function change(props, change) {
        const entries = load();
        const e = entries.find((x) => x.id === props.id);
        if (e) {
            change(e);
            await save(entries);
        }
        return { pop: true };
    }
    /** @type {ViewData} */
    const GONE = { kind: "detail", markdown: "This entry is gone." };

    ctx.AddView({
        id: "rename",
        title: "Rename Entry",
        hidden: true,
        render(props) {
            const e = load().find((x) => x.id === props.id);
            if (!e) return GONE;
            return {
                kind: "form",
                title: "Rename Entry",
                fields: [{ id: "name", title: "Name", type: "text", placeholder: e.files ? fmt.filesTitle(e.files) : fmt.title(e.text) || "Image", value: e.name || "", info: "Search finds the entry by its name and by its text. Empty takes the name away." }],
                actions: [{ id: "save", title: "Save Name" }],
            };
        },
        onSubmit(values, props) {
            return change(props, (e) => {
                const name = String(values.name || "").trim().slice(0, 200);
                if (name) e.name = name;
                else delete e.name;
            });
        },
    });

    let error = "";
    ctx.AddView({
        id: "edit",
        title: "Edit Content",
        hidden: true,
        render(props) {
            const e = load().find((x) => x.id === props.id);
            const shown = error;
            error = "";
            if (!e) return GONE;
            return {
                kind: "form",
                title: "Edit Content",
                fields: [{ id: "text", title: "Text", type: "textarea", value: e.text, error: shown || undefined, info: e.rich ? "Changing the text drops its formatting." : undefined }],
                actions: [{ id: "save", title: "Save Changes" }],
            };
        },
        onSubmit(values, props) {
            const text = String(values.text || "");
            if (!text.trim()) {
                error = "An entry needs some text";
                return { reload: true };
            }
            return change(props, (e) => {
                if (e.text === text) return;
                e.text = text;
                delete e.rich;
            });
        },
    });
};
