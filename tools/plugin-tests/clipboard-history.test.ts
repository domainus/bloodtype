// bun test tools/plugin-tests
import { expect, test } from "bun:test";
import { facts, filesTitle, kind, picture } from "../../plugins/clipboard-history/format.js";
import { add, bytesOf, copied, ageOf, isDisabled, keptFiles, trim, without } from "../../plugins/clipboard-history/history.js";
import { toMarkdown } from "../../plugins/clipboard-history/markdown.js";
import { withBreak } from "../../plugins/clipboard-history/output.js";
import { IDLE, next, step } from "../../plugins/clipboard-history/sequence.js";
import { load } from "./fake";

const image = (path: string, bytes = 10) => ({ path, width: 800, height: 600, bytes });
const text = (t: string, more = {}) => ({ id: t, text: t, at: 1, pinned: false, ...more });

test("tells the kinds apart, also for entries saved before there were kinds", () => {
    expect(["hello", "https://a.b/c", "see https://a.b", "#fa0", "#ffaa00", "rgb(1, 2, 3)", "hsl(120deg 50% 50%)", "#nope"].map((t) => kind(text(t)))).toEqual([
        "text", "link", "text", "color", "color", "color", "color", "text",
    ]);
    expect(kind(text("", { image: image("/a.png") }))).toBe("image");
    expect(kind(text("/a", { files: ["/a"] }))).toBe("file");
});

test("a copy becomes an entry", () => {
    const on = "clipboard" as const;
    expect(copied({ on, text: "  " })).toBeNull();
    expect(copied({ on, text: "x".repeat(30000) })!.text.length).toBe(20000);
    expect(copied({ on, files: ["/a", "/b"] })).toEqual({ text: "/a\n/b", files: ["/a", "/b"] });
    expect(copied({ on, files: Array(501).fill("/a") })).toBeNull();
    expect(copied({ on, image: image("/p.png") })!.image!.path).toBe("/p.png");
});

test("copying something again moves it up and keeps its pin and its read text", () => {
    const old = [text("a"), text("words", { id: "p", image: image("/p.png"), read: true, pinned: true })];
    const now = add(old, { text: "", image: image("/p.png") }, "Preview", 9);
    expect(now.map((e) => e.id)).toEqual(["p", "a"]);
    expect(now[0]).toMatchObject({ text: "words", read: true, pinned: true, app: "Preview", at: 9 });
    // The path of a file as text is not the file.
    expect(add([text("/a")], { text: "/a", files: ["/a"] }, undefined, 9)).toHaveLength(2);
});

test("drops the oldest over either limit, never pins", () => {
    const list = [text("1"), text("i1", { image: image("/1", 60) }), text("i2", { image: image("/2", 60) }), text("p", { pinned: true, image: image("/3", 999) }), text("2"), text("3")];
    expect(trim(list, 3, 100).map((e) => e.id)).toEqual(["1", "i1", "p", "2"]);
    expect(keptFiles(trim(list, 9, 0))).toEqual(["/3"]);
});

test("reads the preferences", () => {
    expect(["Off", "50 MB", "1 GB", undefined].map(bytesOf)).toEqual([0, 5e7, 1e9, 0]);
    expect(isDisabled("Terminal, 1Password", "terminal")).toBe(true);
    expect(isDisabled("Term", "Terminal")).toBe(false);
    expect(isDisabled("", undefined)).toBe(false);
});

test("shows pictures and files", () => {
    expect(picture("/a b.png", image("/a b.png"))).toBe("![Picture](file:/a b.png?w=400&h=300)");
    expect(filesTitle(["/x/a.pdf"])).toBe("a.pdf");
    expect(filesTitle(["/x/folder/", "/b", "/c"])).toBe("folder and 2 more");
    expect(facts(text("", { image: image("/a", 2_100_000), app: "Safari" }), 1).map((f) => f.text)).toEqual(["Just now", "Safari", "800 × 600", "2.1 MB"]);
});

function history(prefs = {}, read = async (_path: string) => "Invoice 4821") {
    const did: unknown[] = [];
    const say = (name: string) => async (...args: unknown[]) => void did.push([name, ...args]);
    const paste = { works: true };
    const { added, store } = load("clipboard-history", {
        Clipboard: { KeepImages: say("keep"), WriteText: say("copy text"), ReadKept: async (p: string) => (p.endsWith("rtf") ? "{\\rtf1 a}" : "<b>a</b>"), WriteImage: say("copy image"), WriteFiles: say("copy files") },
        Paste: { Text: async (...args: unknown[]) => (did.push(["paste", ...args]), paste.works), Image: say("paste image"), Files: say("paste files") },
        Images: { Text: read, Codes: async () => ["https://a.b"] },
        HUD: { Show: (t: string) => void did.push(t) },
    }, { pictures: "250 MB", ...prefs });
    const copy = async (event: object) => {
        await added.capture.run({ on: "clipboard", ...event });
        await added["read-pictures"].run({ on: "clipboard", ...event });
    };
    return { did, paste, copy, store, added, view: added.history, entries: () => store.get("entries") as any[] };
}

test("a copied picture is kept, read, found, pasted and deleted", async () => {
    const h = history();
    await h.copy({ image: image("/p.png"), name: "Preview" });
    expect(h.entries()[0]).toMatchObject({ text: "Invoice 4821", read: true, app: "Preview" });
    const row = h.view.render({}, "", "image").sections[0].items[0];
    expect(row.keywords).toContain("4821");
    expect(h.view.render({}, "", "text").sections).toEqual([]);
    await h.view.onAction("paste", row.id);
    await h.view.onAction("delete", row.id);
    expect(h.did).toEqual([["paste image", "/p.png"], ["keep", [], ["/p.png"]]]);
});

test("a picture from a disabled app is deleted, and reading can be off", async () => {
    const h = history({ disabled: "Preview", read: false }, () => { throw new Error("read"); });
    await h.copy({ image: image("/p.png"), name: "Preview" });
    expect(h.entries()).toEqual([]);
    expect(h.did).toEqual([["keep", [], ["/p.png"]]]);
    await h.copy({ image: image("/q.png"), name: "Safari" });
    expect(h.entries()).toHaveLength(1);
});

test("without tesseract a picture waits to be read", async () => {
    const h = history({}, async () => { throw new Error("Reading the text in pictures needs `tesseract`"); });
    await h.copy({ image: image("/p.png") });
    expect(h.entries()[0].read).toBeUndefined();
});

const rich = (n: number, bytes = 10) => ({ files: [`/c/${n}.html`, `/c/${n}.rtf`], bytes });

test("formatting stays with its text, within a budget, and long texts go without", () => {
    const on = "clipboard" as const;
    expect(copied({ on, text: "a", rich: rich(1) })).toEqual({ text: "a", rich: rich(1) });
    expect(copied({ on, text: "x".repeat(20001), rich: rich(1) })!.rich).toBeUndefined();
    // Copied again as plain text, by "Paste as Plain Text" for one.
    expect(add([text("a", { rich: rich(1), name: "A" })], { text: "a" }, undefined, 9)[0]).toMatchObject({ rich: rich(1), name: "A" });
    const big = [text("1", { rich: rich(1, 40e6) }), text("2", { rich: rich(2, 40e6) }), text("3", { rich: rich(3, 40e6), pinned: true })];
    expect(keptFiles(trim(big, 9, 0))).toEqual([...rich(1).files, ...rich(3).files]);
    expect(trim(big, 9, 0)).toHaveLength(3);
});

test("old entries go by age, and the newest by minutes, never pins", () => {
    const list = [text("new", { at: 90 }), text("pin", { at: 80, pinned: true }), text("old", { at: 10 })];
    expect(trim(list, 9, 0, 50).map((e) => e.id)).toEqual(["new", "pin"]);
    expect(without(list, 30, 100).map((e) => e.id)).toEqual(["pin", "old"]);
    expect([ageOf("1 Week"), ageOf("3 Months"), ageOf("Forever")]).toEqual([7 * 864e5, 90 * 864e5, 0]);
});

test("the sequence goes from the newest to the oldest, and starts over", () => {
    const list = [text("c"), text("b"), text("a")];
    let state: any = IDLE;
    const run = (now: number) => { const r = step(state, { kind: "run" }, list, now, 60e3); state = r.state; return r.paste?.id; };
    expect([run(1), run(2)]).toEqual(["c", "b"]);
    // Its own paste coming back changes nothing; "a" is still next.
    state = step(state, { kind: "copied", what: { text: "b\n" } }, list, 3, 60e3).state;
    expect(next(state, list, 4, 60e3)!.id).toBe("a");
    expect([run(4), run(5), run(6)]).toEqual(["a", undefined, "c"]);
    expect(run(70e3)).toBe("c");
    expect(step(state, { kind: "copied", what: { text: "new" } }, list, 70e3, 60e3).state).toEqual(IDLE);
    expect(step(state, { kind: "reset" }, list, 70e3, 60e3).state).toEqual(IDLE);
});

test("Paste Sequentially says what comes next and leaves the history's order alone", async () => {
    const h = history({ line: true });
    await h.copy({ text: "first" });
    await h.copy({ text: "a", rich: rich(1) });
    await h.added["paste-next"].run();
    await h.copy({ text: "a\n", rich: rich(2) });
    expect(h.entries().map((e) => e.text)).toEqual(["a", "first"]);
    expect(h.view.render({}, "", "all").sections[0].items.map((i: any) => i.accessories[0].tag)).toEqual([undefined, "Next"]);
    await h.added["paste-next"].run();
    await h.added["paste-next"].run();
    expect(h.did).toEqual([
        ["paste", "a\n", { rich: { html: "<b>a</b><br>", rtf: "{\\rtf1 a\\line }" } }],
        "Pasted “a” · Next: “first”",
        ["keep", rich(1).files, rich(2).files],
        ["paste", "first\n"],
        "Pasted “first” · That was the last one",
        "No more copies · Run it again to start over",
    ]);
});

test("text pastes with its formatting, as plain text or as Markdown", async () => {
    const h = history({ plain: false });
    await h.copy({ text: "a", rich: rich(1) });
    const id = h.entries()[0].id;
    for (const how of ["paste-rich", "paste-plain", "paste-markdown", "copy"]) await h.view.onAction(how, id);
    expect(h.did).toEqual([["paste", "a", { rich: { files: rich(1).files } }], ["paste", "a"], ["paste", "**a**"], ["copy text", "a", { files: rich(1).files }]]);
});

test("an entry is named, and its text changed only when saved", async () => {
    const h = history();
    await h.copy({ text: "street", rich: rich(1) });
    const { id } = h.entries()[0];
    await h.added.rename.onSubmit({ name: " Address " }, { id });
    expect(h.view.render({}, "", "all").sections[0].items[0]).toMatchObject({ title: "Address", keywords: ["street", "street"] });
    await h.added.edit.onSubmit({ text: "street" }, { id });
    expect(h.entries()[0].rich).toBeDefined();
    expect(h.added.edit.onSubmit({ text: " " }, { id })).toEqual({ reload: true });
    await h.added.edit.onSubmit({ text: "b" }, { id });
    expect(h.entries()[0]).toMatchObject({ text: "b", name: "Address" });
    expect(h.did).toEqual([["keep", [], rich(1).files]]);
});

test("reads a code in a picture, and deletes the last minutes", async () => {
    const h = history();
    await h.copy({ image: image("/p.png") });
    await h.view.onAction("copy-code", h.entries()[0].id);
    await h.added["delete-recent"].run({ arguments: { from: "5" } });
    expect(h.did).toEqual([["copy text", "https://a.b"], ["keep", [], ["/p.png"]], "Deleted 1 entry"]);
});

test("formatting from a disabled app isn't kept", async () => {
    const h = history({ disabled: "Notes" });
    await h.copy({ text: "a", rich: rich(1), name: "Notes" });
    expect([h.entries(), h.did]).toEqual([[], [["keep", [], rich(1).files]]]);
});

test("a line break goes inside the document", () => {
    expect(withBreak("<html><body><p>a</p></body></html>", false)).toBe("<html><body><p>a</p><br></body></html>");
    expect(withBreak("{\\rtf1 {b}}\n", true)).toBe("{\\rtf1 {b}\\line }");
});

test("turns copied HTML into Markdown", () => {
    const is = (html: string, md: string) => expect(toMarkdown(html)).toBe(md);
    is('<meta charset="utf-8"><h2>Plan <b>B</b></h2><p>One <strong>bold </strong>and <em>it</em>, <a href="https://a.b/c">link</a>.</p>', "## Plan **B**\n\nOne **bold** and *it*, [link](https://a.b/c).");
    is("<ul><li>a<ul><li>b</li></ul></li><li><p>c</p></li></ul><ol start=3><li>x<li>y</ol><blockquote><p>q</p><p>r</p></blockquote>after", "- a\n  - b\n- c\n\n3. x\n4. y\n\n> q\n>\n> r\n\nafter");
    // Google Docs wraps everything in a bold that isn't.
    is('<b style="font-weight:normal"><span style="font-weight:700">G</span> star_case * _x_</b>', "**G** star_case \\* \\_x\\_");
    is("<table><tr><th>A<th>B</tr><tr><td><p>1</p></td><td>2|3</td></tr></table>", "| A | B |\n| --- | --- |\n| 1 | 2\\|3 |");
    is("<style>p{}</style><pre><code>if a &lt; b\n  c</code></pre><p>1. no <code>y`</code></p>", "```\nif a < b\n  c\n```\n\n1\\. no `` y` ``");
    is('<p>a &lt;b&gt; &amp; c<a href="javascript:x">js</a><!-- no --></p><a href="', "a \\<b> & cjs");
});

test("a copy that could not be pasted is still next", async () => {
    const h = history({ line: false });
    await h.copy({ text: "first" });
    await h.copy({ text: "second" });
    h.paste.works = false;
    await h.added["paste-next"].run();
    expect(h.did).toEqual([["paste", "second"]]);
    h.paste.works = true;
    await h.added["paste-next"].run();
    expect(h.did.slice(1)).toEqual([["paste", "second"], "Pasted “second” · Next: “first”"]);
});
