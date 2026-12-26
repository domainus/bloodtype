import { expect, test } from "bun:test";
import q from "../../plugins/files/query.js";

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
