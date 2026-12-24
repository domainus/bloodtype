import { afterAll, expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import a from "../../plugins/backup/archive.js";
import { calls, load } from "./harness";

const temps: string[] = [];
const temp = () => { const d = mkdtempSync(join(tmpdir(), "btbackup-")); temps.push(d); return d; };
afterAll(() => temps.forEach((d) => rmSync(d, { recursive: true, force: true })));

function put(root: string, files: Record<string, string>) {
    for (const [name, text] of Object.entries(files)) { mkdirSync(dirname(join(root, name)), { recursive: true }); writeFileSync(join(root, name), text); }
}
const run = (...args: string[]) => { const p = Bun.spawnSync(args, { env: { ...process.env, COPYFILE_DISABLE: "1" } }); if (p.exitCode) throw new Error(p.stderr.toString()); return p.stdout.toString(); };
const names = (file: string) => run("tar", "-tzf", file).split("\n").filter((n) => n && !n.endsWith("/")).sort();

const DATA = {
    "usage.json": "u", "ai/chats/one it's.json": "chat", "plugins/snippets/store.json": "s", "plugins/mine/store.json": "m",
    "plugins/clipboard-history/store.json": "private", "plugins/screenshots/store.json": "text", "apps.json": "cache", "grants.json": '{"mine":["process"]}',
    "control.lock": "", "camera.json.bad": "x", "restore/data/usage.json": "x",
};
const CONFIG = { "themes/dusk.toml": "t", "plugins/mine/plugin.toml": "id", "plugins/mine/init.js": "code", "plugins/mine/node_modules/x/i.js": "x" };
const HELD = ["bloodtype-backup.json", "config/plugins/mine/init.js", "config/plugins/mine/plugin.toml", "config/themes/dusk.toml", "data/ai/chats/one it's.json", "data/plugins/mine/store.json", "data/plugins/snippets/store.json", "data/usage.json"];

function home() {
    const h = temp();
    put(`${h}/data`, DATA);
    put(`${h}/config`, CONFIG);
    return h;
}
async function exported(h: string, clipboard = false) {
    const out = temp();
    const host = load("backup", { home: h });
    expect(await host.views.export.onSubmit({ folder: [out], clipboard })).toEqual({ pop: true });
    return { host, file: join(out, readdirSync(out)[0]), out };
}

test("one folder for both, as on macOS, splits the same way", () => {
    const all = [...Object.keys(DATA), ...Object.keys(CONFIG)];
    const got = a.chosen(all, undefined, false);
    expect([...got.config.map((f: string) => `config/${f}`), ...got.data.map((f: string) => `data/${f}`)].sort()).toEqual(HELD.slice(1));
});

test("what an archive mustn't hold", () => {
    const M = "bloodtype-backup.json";
    const why = (...n: string[]) => a.danger(`${n.join("\n")}\n`, n.map((x) => `-rw ${x}\n`).join(""));
    expect(why(M, "config/", "data/a..b")).toBeUndefined();
    for (const bad of ["/etc/passwd", "data/../../x", "../x", "data//x", "data/./x", "other/x", "x"]) expect(why(M, bad)).toBeString();
    expect(why("data/x")).toContain("isn't a Blood Type backup");
    expect(a.danger(`${M}\ndata/x\n`, `-rw ${M}\nlrwx data/x -> /etc\n`)).toContain("links");
    expect(a.danger(`${M}\ndata/x\n`, `-rw ${M}\n`)).toContain("links");
    expect(a.danger("", "")).toContain("empty");
    expect(() => a.readManifest('{"app":"Blood Type","format":2}')).toThrow("newer");
    expect(() => a.readManifest("[]")).toThrow("isn't");
    const r = a.restorable(["config/hotkeys.json", "config/plugins/p/plugin.toml", "config/plugins/p/store.json", "config/plugins/q/init.js", "data/plugins/z/plugin.toml", "data/grants.json", "data/plugins/backup/store.json", "data/usage.json"]);
    expect(r).toEqual({ config: ["plugins/p/plugin.toml"], data: ["usage.json"], plugins: ["p"] });
});

test("a backup holds what it says and leaves nothing behind", async () => {
    const h = home();
    const { file, host } = await exported(h);
    expect(names(file)).toEqual(HELD);
    expect(readdirSync(`${h}/data/plugins/backup/support`)).toEqual([]);
    expect(run("stat", process.platform === "darwin" ? "-f%Lp" : "-c%a", file).trim()).toBe("600");
    expect(host.store.made).toMatchObject([{ path: file, kind: "exported" }]);
    // Again in the same minute: a second file.
    await host.views.export.onSubmit({ folder: [dirname(file)], clipboard: true });
    expect(readdirSync(dirname(file)).length).toBe(2);
    const other = host.store.made[1].path;
    expect(names(other)).toContain("data/plugins/clipboard-history/store.json");
});

test("a restore waits for the next start, with what was there backed up", async () => {
    const { file } = await exported(home());
    const h = temp();
    put(`${h}/data`, { "usage.json": "mine", "grants.json": "{}", "camera.json": "c" });
    const host = load("backup", { home: h });
    expect(await host.views.import.onSubmit({ file: [file] })).toEqual({ popToRoot: true });
    const R = `${h}/data/restore`;
    expect(run("find", R, "-type", "f").trim().split("\n").map((f) => f.slice(R.length + 1)).sort()).toEqual([...HELD.slice(1), "data/grants.json", "ready"].sort());
    expect(readFileSync(`${R}/data/grants.json`, "utf8")).toBe("{}\n");
    expect(readFileSync(`${R}/data/ai/chats/one it's.json`, "utf8")).toBe("chat");
    expect(readFileSync(`${h}/data/usage.json`, "utf8")).toBe("mine");
    expect(host.store.made).toMatchObject([{ kind: "before" }]);
    expect(names(host.store.made[0].path)).toContain("data/usage.json");
    expect(calls(host, "BloodType.Run")).toEqual([["run", { action: "cmd:shell.quit" }]]);

    // Still waiting; then cancelled; and one that the app took.
    await host.tasks.schedule.run();
    expect(host.store.pending).toBeDefined();
    const row = (await host.views.backups.render()).sections[0].items[0];
    expect(row.id).toBe("pending");
    rmSync(R, { recursive: true });
    await host.tasks.schedule.run();
    expect(host.store.pending).toBeUndefined();
    expect(calls(host, "HUD.Show")).toEqual([["Your backup is restored"]]);
    expect(await host.views.backups.onAction("restore", file)).toEqual({ reload: true });
    await host.views.backups.onAction("cancel", "pending");
    expect(existsSync(R)).toBe(false);
});

test("saying no, and files that aren't backups, change nothing", async () => {
    const { file } = await exported(home());
    const h = temp();
    const no = load("backup", { home: h, confirm: false });
    expect(await no.views.import.onSubmit({ file: [file] })).toBeUndefined();

    const bad = temp();
    put(bad, { "in/bloodtype-backup.json": '{"app":"Blood Type","format":1,"made":1}', "in/data/usage.json": "x", "plain.tar.gz": "not an archive" });
    const pack = (name: string, ...rest: string[]) => { run("tar", "-czPf", `${bad}/${name}`, "-C", `${bad}/in`, ...rest); return `${bad}/${name}`; };
    run("ln", "-s", "/etc", `${bad}/in/data/link`);
    const link = pack("link.tar.gz", "bloodtype-backup.json", "data");
    rmSync(`${bad}/in/data/link`);
    run("ln", `${bad}/in/data/usage.json`, `${bad}/in/data/hard`);
    const hard = pack("hard.tar.gz", "bloodtype-backup.json", "data");
    rmSync(`${bad}/in/data/hard`);
    put(bad, { "in/out": "x" });
    const up = pack("up.tar.gz", "bloodtype-backup.json", "data", "../in/out");
    const abs = pack("abs.tar.gz", "bloodtype-backup.json", `${bad}/in/out`);
    const none = pack("none.tar.gz", "data");
    const yes = load("backup", { home: h });
    for (const f of [link, hard, up, abs, none, `${bad}/plain.tar.gz`, `${bad}/missing`]) {
        expect(await yes.views.import.onSubmit({ file: [f] })).toEqual({ reload: true });
        const error = yes.views.import.render().fields[0].error;
        expect(error).toStartWith("Can't restore this file: ");
    }
    expect(calls(yes, "Alert.Confirm")).toEqual([]);
    expect(existsSync(`${h}/data/restore`)).toBe(false);
    expect(readdirSync(`${h}/data/plugins/backup/support`)).toEqual([]);
});

test("scheduled backups: only when due, only the newest kept, only its own deleted", async () => {
    const h = home();
    const out = temp();
    const off = load("backup", { home: h });
    await off.tasks.schedule.run();
    expect(calls(off, "Process.Run")).toEqual([]);

    const host = load("backup", { home: h, env: { HOME: out }, prefs: { schedule: "Daily", folder: "~/B", keep: "3" } });
    put(out, { "B/Blood Type Scheduled 2001-01-01 00.00.tar.gz": "not ours" });
    for (let i = 0; i < 5; i++) {
        for (const m of host.store.made ?? []) m.at -= 25 * 3600000;
        await host.tasks.schedule.run();
        await host.tasks.schedule.run();
    }
    expect(host.store.made.length).toBe(3);
    expect(readdirSync(`${out}/B`).length).toBe(4);
    expect(a.due("Weekly", 5)).toBe(5 + 7 * 86400000);

    const bad = load("backup", { home: h, prefs: { schedule: "Weekly", folder: "/dev/null/x" } });
    await bad.tasks.schedule.run();
    expect(bad.store.failed).toContain("Can't write the backup there");
    expect((await bad.views.backups.render()).sections[0].items[0].id).toBe("failed");
}, 20_000);
