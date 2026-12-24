// bun test tools/plugin-tests
import { expect, test } from "bun:test";
import place from "../../plugins/shared/placeholders.js";
import { escaped, render } from "../../plugins/snippets/formatted.js";
import links from "../../plugins/quicklinks/links.js";
import { calls, load } from "./harness";

const s = (text: string) => ({ id: "s", name: "S", keyword: "", text });
const now = new Date(2026, 11, 24, 9, 5);
const outside = {
    Clipboard: { ReadText: async (o?: { offset: number }) => (o ? `copy ${o.offset}` : "now & here"), WriteText: async () => {} },
    Selection: { Get: async () => "https://a.b/c?d=é" },
    BloodType: { Run: async (_: string, { query }: any) => (query === "6*7" ? { answer: "42", copy: "42" } : { answer: null, copy: null }) },
} as any;

test("what a text reads is named, gathered and filled in", async () => {
    const t = s('{clipboard} {clipboard offset=2 | uppercase} {calculator expression="6*7"} {calculator expression="?"} {clipboard offset=9} {browser-tab}');
    const { needs } = place.expand(t, [], { now, values: {} });
    expect(needs).toEqual(["clipboard:0", "clipboard:2", "calculator:6*7", "calculator:?"]);
    const values = await place.gather(needs, outside);
    // What isn't a placeholder here, or can't be worked out, stays as written.
    expect(place.expand(t, [], { now, values }).text).toBe('now & here COPY 2 42 {calculator expression="?"} {clipboard offset=9} {browser-tab}');
});

test("a link encodes its values unless they are raw, and a path never", () => {
    const values = { "clipboard:0": "a b&c", selection: "https://a.b/c" };
    expect(links.fill("https://x.y/?q={clipboard | trim | uppercase}&d={date format=\"yyyy/MM\"}", "", values)).toBe(`https://x.y/?q=A%20B%26C&d=${new Date().getFullYear()}%2F${String(new Date().getMonth() + 1).padStart(2, "0")}`);
    expect(links.fill("https://x.y/{clipboard | percent-encode}/{clipboard | raw}", "", values)).toBe("https://x.y/a%20b%26c/a b&c");
    expect(links.fill("~/Notes/{clipboard}.md", "", values)).toBe("~/Notes/a b&c.md");
    expect(["{selection | raw}", "{selection}", "https://x.y/{selection}", "~/{clipboard}"].map(links.opens)).toEqual([true, false, true, true]);
    expect(links.fromRaycast("https://x.y/{clipboard}/{Name}")).toBe('https://x.y/{clipboard}/{argument name="Name"}');
});

test("a quicklink reads the selection and the clipboard when it opens", async () => {
    const h = load("quicklinks", { services: outside, store: { links: [
        { id: "a", name: "A", link: "https://x.y/?s={selection}&c={clipboard offset=1}&q={query}", keyword: "a" }, { id: "b", name: "B", link: "{selection | raw}", keyword: "" },
    ] } });
    await h.items.links.run("a", "me");
    await h.items.links.run("b");
    expect(calls(h, "Open.Url")).toEqual([["https://x.y/?s=https%3A%2F%2Fa.b%2Fc%3Fd%3D%C3%A9&c=copy%201&q=me"], ["https://a.b/c?d=é"]]);
});

const html = (md: string) => render(md).html.replace('<meta charset="utf-8">', "");

test("Markdown becomes both forms", () => {
    expect(render("Hi **Maya & *co***, see [docs](https://a.b/?x=1&y=2)\nBye")).toEqual({
        html: '<meta charset="utf-8">Hi <b>Maya &amp; <i>co</i></b>, see <a href="https://a.b/?x=1&amp;y=2">docs</a><br>Bye', text: "Hi Maya & co, see docs\nBye",
    });
    expect(render("# T\n- a\n  - b\n- c\n\n3. x\n4. y").text).toBe("T\n\n• a\n  • b\n• c\n\n3. x\n4. y");
    expect(html("# T\n- a\n  - b\n- c\n\n3. x")).toBe('<h1>T</h1><ul><li>a<ul><li>b</li></ul></li><li>c</li></ul><ol start="3"><li>x</li></ol>');
    expect(html("> q\n\n```\n<a> **b**\n```")).toBe("<blockquote><p>q</p></blockquote><pre><code>&lt;a&gt; **b**</code></pre>");
    expect(html("snake_case_name 2 * 3 * 4 \\*x\\* [a](javascript:x) <b>")).toBe("snake_case_name 2 * 3 * 4 *x* [a](javascript:x) &lt;b&gt;");
});

test("a value is never taken for Markdown", () => {
    for (const v of ["**a** _b_ `c` [d](https://e.f)", "- x\n1. y\n# z", "a\\*b ~~c~~ <i>"]) expect(render(escaped(v)).text).toBe(v);
});

test("a formatted snippet pastes both forms, the caret where it was", async () => {
    const given = { store: { snippets: [{ id: "1", name: "A", keyword: ";a", text: "Dear **{clipboard}**,{cursor} _bye_", formatted: true }] }, services: { ...outside, Paste: { Text: (...a: any[]) => { h.log.push(["Paste.Text", ...a]); return Promise.resolve(); } } } };
    const h: any = load("snippets", given);
    await h.items.snippets.run("1");
    expect(calls(h, "Paste.Text")).toEqual([["Dear now & here, bye", { cursor: 4, rich: { html: '<meta charset="utf-8">Dear <b>now &amp; here</b>, <i>bye</i>' } }]]);
    h.views.edit.onSubmit({ name: "A", keyword: ";a", text: "x", tags: "", formatted: false }, { id: "1" });
    expect(h.store.snippets[0].formatted).toBeUndefined();
});
