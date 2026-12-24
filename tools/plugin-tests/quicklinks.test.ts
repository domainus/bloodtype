import { expect, test } from "bun:test";
import { mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import x from "../../plugins/quicklinks/exchange.js";
import { LIBRARY } from "../../plugins/quicklinks/library.js";
import l from "../../plugins/quicklinks/links.js";
import { calls, load } from "./harness";

const two = 'https://github.com/{argument name="Owner"}/{argument name="Repo" default="dot files"}?o={argument name="Owner"}';

test("arguments are read and filled", () => {
    expect(l.asks(two)).toEqual([{ name: "Owner", fallback: undefined, options: [] }, { name: "Repo", fallback: "dot files", options: [] }]);
    expect(l.fill(two, "a b")).toBe("https://github.com/a%20b/dot%20files?o=a%20b");
    expect(l.fill(two, { Owner: "me", Repo: "x" })).toBe("https://github.com/me/x?o=me");
    expect([l.ready(two, "a"), l.ready(two, ""), l.ready("https://a.b/{argument name=\"A\"}/{argument name=\"B\"}", "a")]).toEqual([true, false, false]);
    expect(l.fill("https://x.y/?q={query}&r={argument}", "a&b")).toBe("https://x.y/?q=a%26b&r=a%26b");
    expect(l.fill("~/Notes/{query}.md", "a b")).toBe("~/Notes/a b.md");
    expect([l.takesQuery("https://x.y"), l.takesQuery("https://x.y/{query}")]).toEqual([false, true]);
    expect(l.asks('https://x.y/{argument name="To" options="en, fr"}')[0].options).toEqual(["en", "fr"]);
});

test("the library's links all work, each keyword once", () => {
    const all = LIBRARY.flatMap((g: any) => g.links);
    for (const q of all) {
        expect(l.takesQuery(q.link)).toBe(true);
        expect(() => new URL(l.resolve(l.fill(q.link, "a b"))!.target)).not.toThrow();
    }
    expect(new Set(all.map((q: any) => q.keyword)).size).toBe(all.length);
});

const raycast = `[
  { "link": "https://duckduckgo.com/?q={argument}", "name": "Search DuckDuckGo" },
  { "openWith": "Finder", "iconName": "folder-16", "link": "~/Downloads", "name": "Downloads" },
  { "link": "shortcuts://run-shortcut?Name={Test}", "name": "Run Apple Shortcut" },
  { "name": "none" }, { "name": "bad", "link": "just words" } ]`;

test("Raycast's JSON", () => {
    const read = x.fromJson(raycast);
    expect(read.left).toBe(2);
    expect(read.found.map((q: any) => [q.name, q.link, q.app])).toEqual([["Search DuckDuckGo", "https://duckduckgo.com/?q={argument}", undefined], ["Downloads", "~/Downloads", "Finder"], ["Run Apple Shortcut", 'shortcuts://run-shortcut?Name={argument name="Test"}', undefined]]);
    expect(x.fromJson(x.toJson(read.found)).found).toEqual(read.found);
});

test("the forms import, skip duplicates, ask once and export", async () => {
    const dir = mkdtempSync(`${tmpdir()}/ql `);
    writeFileSync(`${dir}/in.json`, raycast.replace("[", '[{"name":"Mine","link":"https://a.b","keyword":"GH"},{"name":"GitHub","link":"https://github.com"},'));
    const h = load("quicklinks", { store: { links: [{ id: "1", name: "GitHub", link: "https://github.com", keyword: "gh", at: 1 }] }, confirm: true });
    expect(await h.views.import.onSubmit({ files: [`${dir}/in.json`] }, {})).toEqual({ pop: true });
    expect(h.store.links.map((q: any) => [q.name, q.keyword])).toEqual([["GitHub", "gh"], ["Search DuckDuckGo", ""], ["Downloads", ""], ["Run Apple Shortcut", ""], ["Mine", ""]]);
    expect(calls(h, "Alert.Confirm").length).toBe(1);
    expect(calls(h, "Toast.Show")[0][0]).toMatchObject({ title: "Imported 4 quicklinks", message: "1 duplicate skipped, 2 not imported" });
    await h.views.export.onSubmit({ folder: [dir] }, {});
    const out = readdirSync(dir).find((f) => f.startsWith("Quicklinks "))!;
    expect(JSON.parse(readFileSync(`${dir}/${out}`, "utf8"))[2]).toEqual({ name: "Downloads", link: "~/Downloads", openWith: "Finder" });
});

test("a quicklink opens in its app, and asks for what it lacks", async () => {
    const h = load("quicklinks", { store: { links: [{ id: "f", name: "D", link: "~/Downloads", keyword: "", app: "Finder" }, { id: "g", name: "R", link: two.replace(' default="dot files"', ""), keyword: "r" }] } });
    expect(await h.items.links.run("f")).toEqual({ close: true });
    expect(calls(h, "Open.With")).toEqual([["~/Downloads", "Finder"]]);
    expect(h.items.links.run("g", "me")).toEqual({ push: "query", props: { id: "g", text: "me" } });
    expect(h.views.query.render({ id: "g", text: "me" }).fields.map((f: any) => [f.title, f.value])).toEqual([["Owner", "me"], ["Repo", ""]]);
    await h.views.query.onSubmit({ arg0: "me", arg1: "x" }, { id: "g" });
    expect(calls(h, "Open.Url")).toEqual([["https://github.com/me/x?o=me"]]);
});

test("a browser's tab fills in the form, on macOS alone", () => {
    const h = load("quicklinks", { platform: "macos" });
    expect(h.commands["from-tab"].run({ window: { url: "https://a.b/c", app: "Google Chrome", title: "Some - Page - Google Chrome - Me" } })).toEqual({ push: "edit", props: { name: "Some - Page", link: "https://a.b/c" } });
    expect(load("quicklinks", { platform: "linux" }).commands["from-tab"]).toBeUndefined();
});
