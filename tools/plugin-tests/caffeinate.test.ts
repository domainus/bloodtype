import { afterEach, expect, test } from "bun:test";
import { calls, load, type Host } from "./harness";

const { lock, status, next } = require("../../plugins/caffeinate/awake.js");
const MIN = 60000, T = new Date(2026, 5, 1, 14, 0).getTime();

/** Programs that stay, as the host has them: `Read` waits for a line, or for the end. */
function programs(works = true) {
  const open = new Map<string, { args: any[]; waiting: ((v: any) => void)[]; lines: string[] | null }>();
  let n = 0;
  const end = (id: string) => { const p = open.get(id)!; p.lines = null; p.waiting.splice(0).forEach((f) => f(null)); open.delete(id); };
  return {
    open, end,
    service: {
      Open: async (...args: any[]) => { const id = `p${++n}`; open.set(id, { args, waiting: [], lines: ["on"] }); if (!works) end(id); return id; },
      Read: (id: string) => {
        const p = open.get(id);
        if (!p) return Promise.resolve(null);
        if (p.lines?.length) return Promise.resolve(p.lines.splice(0));
        return new Promise((done) => p.waiting.push(done));
      },
      Close: async (id: string) => end(id),
    },
  };
}
const running: ReturnType<typeof programs>[] = [];
afterEach(() => { for (const p of running.splice(0)) for (const id of [...p.open.keys()]) p.end(id); });

function start(given: any = {}, works = true) {
  const p = programs(works), alive = { now: true };
  running.push(p);
  const h = load("caffeinate", { platform: "linux", ...given, services: {
    Process: { ...p.service, Run: async (...a: any[]) => { h.log.push(["Process.Run", ...a]); return { status: alive.now ? 0 : 1, stdout: "", stderr: "" }; } },
    Apps: { Running: async () => [{ pid: 7, name: "Steam" }, { pid: 5, name: "Blender" }] },
  } });
  return { h, p, alive };
}
const row = (h: Host) => h.items.now?.items[0]?.subtitle;

test("the lock is the system's own, and ends with its input", () => {
  expect(lock(true, true)[1][0]).toBe("-di");
  expect(lock(true, false)[1][0]).toBe("-i");
  expect(lock(false, true)[1].at(-1)).toBe("idle:sleep");
  expect(lock(false, false)[1].at(-1)).toBe("sleep");
});

test.if(process.platform === "darwin")("caffeinate says that it holds, and goes when its input ends", async () => {
  const [program, args] = lock(true, false);
  const p = Bun.spawn([program, ...args], { stdin: "pipe", stdout: "pipe" });
  const { value } = await p.stdout.getReader().read();
  expect(new TextDecoder().decode(value)).toBe("on\n");
  p.stdin.end();
  expect(await p.exited).toBe(0);
});

test("how a stretch reads, and when it is looked at again", () => {
  expect(status({ until: null }, T)).toBe("Until you turn it off");
  expect(status({ until: T + 90 * MIN }, T)).toBe("Until 15:30 · 1 h 30 min left");
  expect(status({ until: null, app: { pid: 1, name: "Steam" } }, T)).toBe("While Steam runs");
  expect([next({ until: null }, T), next({ until: T + 90 * MIN + 5000 }, T), next({ until: T + 2 * MIN }, T)]).toEqual([null, T + 5050, T + MIN + 50]);
});

test("on holds one lock, shows it, and off lets go", async () => {
  const { h, p } = start();
  expect(await h.commands.on.run({ arguments: {} })).toEqual({ close: true });
  expect(p.open.size).toBe(1);
  expect(row(h)).toBe("Until you turn it off");
  expect(calls(h, "MenuBar.Show")[0][0].rows.map((r: any) => r.title)).toEqual(["Until you turn it off", "Decaffeinate"]);
  await h.commands.for.run({ arguments: { length: "45m" } });
  expect(p.open.size).toBe(1);
  expect(row(h)).toContain("45 min left");
  await h.commands.more.run();
  expect(row(h)).toContain("1 h 15 min left");
  await h.commands.toggle.run();
  expect([p.open.size, h.store.stretch, row(h)]).toEqual([0, undefined, undefined]);
  expect(calls(h, "HUD.Show").at(-1)).toEqual(["The computer may sleep again"]);
});

test("a length is typed or picked", async () => {
  const { h, p } = start();
  expect(await h.commands.for.run({ arguments: {} })).toEqual({ push: "lengths" });
  await h.commands.for.run({ arguments: { length: "soon" } });
  expect([calls(h, "Toast.Show").length, p.open.size]).toEqual([1, 0]);
  expect(h.views.lengths.render().items.map((i: any) => i.title)).toEqual(["15 min", "30 min", "1 h", "2 h", "4 h", "8 h"]);
  await h.views.lengths.onAction("for", "120");
  expect(row(h)).toContain("2 h left");
});

test("it goes on after a restart, and ends on time", async () => {
  const { h, p } = start({ store: { stretch: { until: Date.now() + 5 * MIN } } });
  expect((await h.tasks.clock.run({ on: "start" })).next).toBeGreaterThan(Date.now());
  expect(p.open.size).toBe(1);
  h.store.stretch = { until: Date.now() - 1 };
  expect(await h.tasks.clock.run({ on: "next" })).toEqual({ next: null });
  expect([p.open.size, h.store.stretch]).toEqual([0, undefined]);
});

test("it lasts as long as an app", async () => {
  const { h, p, alive } = start();
  expect((await h.views.while.render()).items.map((i: any) => i.title)).toEqual(["Blender", "Steam"]);
  await h.views.while.onAction("while", "7");
  expect(row(h)).toBe("While Steam runs");
  await h.tasks.clock.run({ on: "next" });
  expect(p.open.size).toBe(1);
  alive.now = false;
  await h.tasks.clock.run({ on: "next" });
  expect(p.open.size).toBe(0);
});

test("the display's setting changes the lock at once", async () => {
  const { h, p } = start();
  await h.commands.on.run({ arguments: {} });
  h.prefs.display = false;
  await h.tasks.clock.run({ on: "preferences" });
  expect([...p.open.values()].map((o) => o.args[1].at(-1))).toEqual(["sleep"]);
  expect(h.store.stretch).toEqual({ until: null });
});

test("it never says awake when it isn't", async () => {
  const failed = start({}, false);
  expect(await failed.h.commands.on.run({ arguments: {} })).toBeUndefined();
  expect(calls(failed.h, "Toast.Show")[0][0]).toContain("Can't keep the computer awake");
  expect([failed.h.store.stretch, row(failed.h)]).toEqual([undefined, undefined]);
  // Ended from outside.
  const { h, p } = start();
  await h.commands.on.run({ arguments: {} });
  p.end([...p.open.keys()][0]);
  await Bun.sleep(5);
  expect([h.store.stretch, row(h)]).toEqual([undefined, undefined]);
});
