// bun test tools/plugin-tests
import { expect, test } from "bun:test";
import { named, percent, quittable } from "../../plugins/system/apps.js";
import { load } from "./fake";

const app = (pid: number, name: string, bundleId?: string) => ({ pid, name, bundleId });
const apps = [app(1, "Finder", "com.apple.finder"), app(2, "Blood Type"), app(3, "Mail"), app(4, "Notes"), app(5, "Dateien", "com.apple.finder")];

test("quits neither Finder, Blood Type nor the app in front", () => {
    expect(quittable(apps).map((a) => a.pid)).toEqual([3, 4]);
    expect(quittable(apps, 4).map((a) => a.pid)).toEqual([3]);
});

test("names a few apps and counts the rest", () => {
    expect(named([app(1, "A")])).toBe("A");
    expect(named([app(1, "A"), app(2, "B")])).toBe("A and B");
    expect(named("ABCDEF".split("").map((n, i) => app(i, n)))).toBe("A, B, C and 3 more");
});

test("reads a volume", () => {
    expect([percent("40"), percent(" 40 %"), percent("0"), percent("100")]).toEqual([40, 40, 0, 100]);
    expect([percent("101"), percent("-5"), percent("loud"), percent("")]).toEqual([null, null, null, null]);
});

const running = [app(1, "Finder", "com.apple.finder"), { ...app(3, "Mail"), path: "/A/Mail.app" }, app(4, "Notes")];

function system(yes: boolean) {
    const did: string[] = [];
    let up = running;
    const { added } = load("system", {
        Apps: {
            Running: async () => up,
            Frontmost: async () => running[1],
            Quit: async (pid: number) => void (did.push(`quit ${pid}`), (up = up.filter((a) => a.pid !== pid))),
        },
        Alert: { Confirm: async (a: { title: string }) => (did.push(a.title), yes) },
        Open: { Path: async (p: string) => void did.push(`open ${p}`) },
        System: { Run: async (a: string) => (did.push(a), "") },
    });
    return { did, run: (id: string, args = {}) => added[id].run({ arguments: args }) };
}

test("quitting every app asks first", async () => {
    const no = system(false);
    await no.run("quit-all");
    expect(no.did).toEqual(["Quit every app?"]);
    const yes = system(true);
    await yes.run("quit-others");
    expect(yes.did).toEqual(["Quit every app except Mail?", "quit 4"]);
});

test("restarts the app in front once it has quit", async () => {
    const s = system(true);
    await s.run("restart-frontmost");
    expect(s.did).toEqual(["quit 3", "open /A/Mail.app"]);
});

test("sets the volume typed, and runs a preset", async () => {
    const s = system(true);
    await s.run("set-volume", { percent: "140" });
    await s.run("set-volume", { percent: "40%" });
    await s.run("set-volume-25");
    expect(s.did).toEqual(["set-volume:40", "set-volume:25"]);
});
