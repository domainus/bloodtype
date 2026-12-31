import { expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import q from "../../plugins/files/query.js";
import verbs from "../../plugins/files/verbs.js";
import { calls, load } from "./harness";

test("facts read both systems' stat", () => {
    const f = q.readFacts("Directory\t5\t/a b\ndirectory\t6\t/c\nRegular File\t7\t/d\nregular empty file\t8\t/e\tf\n");
    expect([...f.values()].map((x) => [x.path, x.folder, x.modified])).toEqual([["/a b", true, 5000], ["/c", true, 6000], ["/d", false, 7000], ["/e\tf", false, 8000]]);
});

const mac = process.platform === "darwin";

test("a duplicate goes beside the file, under the first free name, with its ending", async () => {
    const dir = mkdtempSync(`${tmpdir()}/bt files-`);
    const h = load("files");
    writeFileSync(`${dir}/-a $(x).tar.txt`, "one");
    mkdirSync(`${dir}/v1.2`);
    writeFileSync(`${dir}/v1.2/in`, "two");
    writeFileSync(`${dir}/.env`, "three");
    for (const f of ["-a $(x).tar.txt", "-a $(x).tar.txt", "v1.2", ".env"]) expect(await h.views.search.onAction("duplicate", `${dir}/${f}`)).toEqual({ reload: true });
    expect(readdirSync(dir).sort()).toEqual(["-a $(x).tar copy 2.txt", "-a $(x).tar copy.txt", "-a $(x).tar.txt", ".env", ".env copy", "v1.2", "v1.2 copy"].sort());
    expect(readFileSync(`${dir}/v1.2 copy/in`, "utf8")).toBe("two");
    // One that is gone says so, and nothing is made.
    expect(await h.views.search.onAction("duplicate", `${dir}/gone`)).toBeUndefined();
    expect(calls(h, "Toast.Show").at(-1)![0]).toMatchObject({ style: "failure", message: "“gone” isn't there any more" });
    expect(existsSync(`${dir}/gone copy`)).toBe(false);
    // An app is one thing with an ending; a folder with a dot isn't.
    expect(verbs.duplicate("/A/X.app", true, true).args.slice(3)).toEqual(["/A/X.app", "/A/X", ".app", "mac"]);
});

test("a terminal opens in the file's folder, in the one chosen", () => {
    expect([verbs.folderAt("/a/b.txt", false), verbs.folderAt("/a/b", true), verbs.folderAt("/x", false)]).toEqual(["/a", "/a/b", "/"]);
    expect(verbs.terminal("/a b", "", true)).toEqual({ program: "/usr/bin/open", args: ["-a", "Terminal", "/a b"] });
    expect(verbs.terminal("/a b", "iTerm", true).args[1]).toBe("iTerm");
    const linux = verbs.terminal("/a; x", "foot", false);
    expect(linux.args.slice(2)).toEqual(["sh", "/a; x", "foot"]);
    expect(linux.args[1]).not.toContain("/a; x");
});

test.if(!mac)("on Linux the terminal is told its folder in its own words", async () => {
    const dir = mkdtempSync(`${tmpdir()}/bt term-`);
    writeFileSync(`${dir}/konsole`, `#!/bin/sh\nprintf '%s|' "$PWD" "$@" > "${dir}/said.new"; mv "${dir}/said.new" "${dir}/said"\n`, { mode: 0o755 });
    const c = verbs.terminal(dir, "konsole", false);
    expect(Bun.spawnSync([c.program, ...c.args], { env: { PATH: `${dir}:/usr/bin:/bin` } }).exitCode).toBe(0);
    for (let i = 0; i < 100 && !existsSync(`${dir}/said`); i++) await Bun.sleep(20);
    expect(readFileSync(`${dir}/said`, "utf8")).toBe(`${dir}|--workdir|${dir}|`);
});

test("Share is macOS's alone, and hands over the path and the service as arguments", () => {
    expect(load("files", { platform: "linux" }).views.share).toBeUndefined();
    expect(load("files", { platform: "macos" }).views.share.hidden).toBe(true);
    expect(verbs.share("/a'b", 'Mail"').args.slice(4)).toEqual(["/a'b", 'Mail"']);
});

test("names with every word come first, then what the words are about, then other names", () => {
    const hit = (name: string) => ({ path: `/h/${name}`, name, folder: false, where: "~" });
    const about = { on: true, hits: [hit("scan.pdf"), hit("my lease.pdf")], read: ["pdf", "last spring"], files: 9, left: 1200 };
    expect(q.sections("lease pdf", [hit("my lease.pdf"), hit("lapse.pd")], about).map((x) => [x.title, x.hits.map((h) => h.name)])).toEqual([
        ["Names", ["my lease.pdf"]],
        ["By What They're About · pdf · last spring · 1,200 files left to read", ["scan.pdf"]],
        ["Similar Names", ["lapse.pd"]],
    ]);
    expect(q.sections("x", [hit("y")], { on: false, hits: [], read: [], files: 0, left: 0 }).map((x) => x.title)).toEqual(["Names"]);
});

/** Search Files over stand-in answers; `asked` is what the Files service was asked. */
function screen(on: boolean, found: Partial<Record<"Search" | "Recent" | "Inside", string[]>> & { Ask?: string[] } = {}) {
    const asked: any[][] = [];
    const hits = (names: string[] = []) => names.map((name) => ({ path: `/h/${name}`, name, folder: false, where: "~" }));
    const list = (m: "Search" | "Recent" | "Inside") => async (...a: any[]) => (asked.push([m, ...a]), hits(found[m]));
    const Files = { Search: list("Search"), Recent: list("Recent"), Inside: list("Inside"), Ask: async (...a: any[]) => (asked.push(["Ask", ...a]), { on, hits: hits(found.Ask), read: [], files: 1, left: 0 }) };
    return { asked, view: load("files", { prefs: { meaning: on }, services: { Files } }).views.search };
}
const titles = (v: any) => (v.sections ? v.sections.flatMap((s: any) => s.items) : v.items).map((i: any) => i.title);

test("each filter asks the host's index for what it says", async () => {
    const s = screen(true, { Search: ["a.png"], Inside: ["b.ts"], Recent: ["c.md"], Ask: ["d.pdf"] });
    expect(titles(await s.view.onSearch(" cat ", {}, "names:images"))).toEqual(["a.png"]);
    expect(titles(await s.view.onSearch("cat", {}, "contents:code"))).toEqual(["b.ts"]);
    expect(titles(await s.view.onSearch("", {}, "names:documents"))).toEqual(["c.md"]);
    expect(titles(await s.view.onSearch("~/x", {}, "names"))).toEqual(["a.png"]);
    expect(titles(await s.view.onSearch("cat", {}, "names"))).toEqual(["d.pdf", "a.png"]);
    expect(s.asked).toEqual([["Search", "cat", 50, "images"], ["Inside", "cat", 50, "code"], ["Recent", 50, "documents"], ["Search", "~/x", 50], ["Search", "cat", 50], ["Ask", "cat", 20]]);
});

test("reading files is offered only where it would have helped", async () => {
    expect(titles(await screen(false).view.onSearch("my lease", {}, "names"))).toEqual(["Find Files by What They're About"]);
    expect(titles(await screen(false, { Ask: ["x.pdf"] }).view.onSearch("pdfs from may", {}, "names"))).toEqual(["x.pdf"]);
    expect(titles(await screen(true).view.onSearch("my lease", {}, "names"))).toEqual([]);
});
