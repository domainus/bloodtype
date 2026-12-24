// bun test tools/plugin-tests
import { expect, test } from "bun:test";
import { facts, filesTitle, kind, picture } from "../../plugins/clipboard-history/format.js";
import { add, bytesOf, copied, isDisabled, pictures, trim } from "../../plugins/clipboard-history/history.js";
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
    expect(pictures(trim(list, 9, 0))).toEqual(["/3"]);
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
    const { added, store } = load("clipboard-history", {
        Clipboard: { KeepImages: say("keep"), WriteImage: say("copy image"), WriteFiles: say("copy files") },
        Paste: { Image: say("paste image"), Files: say("paste files") },
        Images: { Text: read },
    }, { pictures: "250 MB", ...prefs });
    const copy = async (event: object) => {
        await added.capture.run({ on: "clipboard", ...event });
        await added["read-pictures"].run({ on: "clipboard", ...event });
    };
    return { did, copy, store, view: added.history, entries: () => store.get("entries") as any[] };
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
