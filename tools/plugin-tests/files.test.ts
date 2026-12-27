import { expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import q from "../../plugins/files/query.js";
import verbs from "../../plugins/files/verbs.js";
import { calls, load } from "./harness";

const home = "/home/me";
const s = q.scope("~, /mnt/data/", "Secret, ~/Old", home);
const names = q.readFilter("names:images");

test("the scope is the preferences', with what is always skipped", () => {
    expect(s.folders).toEqual([home, "/mnt/data"]);
    expect(q.wanted(`${home}/a.txt`, s)).toBe(true);
    for (const p of [`${home}/Library/x`, `${home}/Old/x`, `${home}/a/node_modules/x`, `${home}/Secret/x`, "/etc/passwd", `${home}2/x`]) expect(q.wanted(p, s)).toBe(false);
    expect(q.wanted(`${home}/Older/x`, s)).toBe(true);
});

test("a query's quotes and operators stay inside its string", () => {
    const typed = 'a" || kMDItemFSName == "*" \\';
    expect(q.predicate(typed, false, undefined)).toBe(
        'kMDItemFSName == "*a\\"*"cd && kMDItemFSName == "*||*"cd && kMDItemFSName == "*kMDItemFSName*"cd && kMDItemFSName == "*==*"cd && kMDItemFSName == "*\\"\\*\\"*"cd && kMDItemFSName == "*\\\\*"cd',
    );
    expect(q.predicate('say "hi" || x*', true, undefined)).toBe('kMDItemTextContent == "say*"cdw && kMDItemTextContent == "hi*"cdw && kMDItemTextContent == "x*"cdw');
    expect(q.predicate(' "" ', true, undefined)).toBeUndefined();
    expect(q.predicate("été", true, "code")).toStartWith('kMDItemTextContent == "été*"cdw && (kMDItemContentTypeTree == "public.source-code" ||');
});

test("what is typed is an argument, never the script", () => {
    const typed = "$(rm -rf ~); -x";
    const mac = q.macSearch(typed, names, s)!;
    expect(mac.args[1]).not.toContain("rm -rf");
    for (const way of [...q.linuxSearch(typed, names, s), ...q.linuxSearch(typed, q.readFilter("contents"), s)]) {
        for (const c of way) {
            expect(c.args[1]).not.toContain("rm -rf");
            // Behind `-e`, `--` or stripped to words, so a leading dash is no option.
            const at = c.args.indexOf(typed);
            if (at >= 0) expect(c.args[at - 1]).toBe("-e");
        }
    }
});

test("paths keep their order, without repeats, by ending", () => {
    const out = `\x1b[0m${home}/b.PNG\n${home}/a.txt\n${home}/b.PNG\nElapsed: 3 msecs\n/etc/x.png\n`;
    expect(q.paths(out, s, undefined)).toEqual([`${home}/b.PNG`, `${home}/a.txt`]);
    expect(q.paths(out, s, "images")).toEqual([`${home}/b.PNG`]);
});

test("an index of an image-based system names the home folder as its user does", () => {
    expect(q.paths(`/var/home/me/a.txt\n/var/lib/x\n`, s, undefined)).toEqual([`${home}/a.txt`]);
    const real = q.scope("~", "", "/var/home/me");
    expect(q.paths("/var/home/me/a.txt\n", real, undefined)).toEqual(["/var/home/me/a.txt"]);
});

test("the best name comes first", () => {
    expect(q.ranked("cat", ["/x/concat.png", "/x/my cat.png", "/x/catalog.png", "/x/cat.png", "/x/dog.png"])).toEqual(["/x/cat.png", "/x/catalog.png", "/x/my cat.png", "/x/concat.png", "/x/dog.png"]);
});

test("facts read both systems' stat", () => {
    const f = q.readFacts("Directory\t5\t/a b\ndirectory\t6\t/c\nRegular File\t7\t/d\nregular empty file\t8\t/e\tf\n");
    expect([...f.values()].map((x) => [x.path, x.folder, x.modified])).toEqual([["/a b", true, 5000], ["/c", true, 6000], ["/d", false, 7000], ["/e\tf", false, 8000]]);
});

test("recent files, newest first", () => {
    const out = `${home}/old one.txt   kMDItemLastUsedDate = 2026-12-01 10:00:00 +0000\n${home}/new.txt   kMDItemLastUsedDate = 2026-12-20 10:00:00 +0000\n/etc/x   kMDItemLastUsedDate = 2026-12-20 10:00:00 +0000\n${home}/none   kMDItemLastUsedDate = (null)\n`;
    expect(q.readRecentSpotlight(out, s).map((r) => r.path)).toEqual([`${home}/new.txt`, `${home}/old one.txt`]);
    const xml = `<xbel><bookmark href="file:///home/me/a%20b&amp;c.txt" added="2026-12-01T00:00:00Z" modified="2026-12-01T00:00:00Z" visited="2026-12-02T00:00:00Z">
<bookmark href="https://x.y" added="2026-12-01T00:00:00Z"/><bookmark href="file:///home/me/new.md" added="2026-12-01T00:00:00Z" modified="2026-12-03T00:00:00Z"/></xbel>`;
    expect(q.readRecentXbel(xml, s).map((r) => r.path)).toEqual([`${home}/new.md`, `${home}/a b&c.txt`]);
    expect(q.folderOf(`${home}/x/a.txt`, home)).toBe("~/x");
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
