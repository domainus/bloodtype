import { expect, test } from "bun:test";
import { join } from "node:path";
import { startFolder } from "../raycast/test/harness";

const FOLDER = join(import.meta.dir, "../../plugins/focus");
const m = require(join(FOLDER, "session.js"));
const rules = require(join(FOLDER, "rules.js"));

const MIN = 60000, T = new Date(2026, 5, 1, 14, 0).getTime();
const setup = { goal: "Write", mode: "block", categories: ["social"], apps: [], sites: [] };
const walk = (...steps: [any, number][]) => steps.reduce<[any, any[]]>(([s], [e, at]) => m.step(s, e, T + at * MIN), [m.IDLE, []]);
const start = { on: "start", setup, minutes: 25 };

test("a session runs, ends by itself and says how long it was", () => {
  const [s, effects] = walk([start, 0]);
  expect(effects).toEqual([{ do: "enforce" }]);
  expect([m.next(s), m.left(s, T + 5 * MIN), m.focused(s, T + 5 * MIN)]).toEqual([T + 25 * MIN, 20 * MIN, 5 * MIN]);
  expect(m.step(s, { on: "tick" }, T + 24 * MIN)).toEqual([s, []]);
  // Found over long after, it still ended on time.
  expect(m.step(s, { on: "tick" }, T + 300 * MIN)).toEqual([m.IDLE, [{ do: "over", record: { goal: "Write", started: T, ended: T + 25 * MIN, focused: 25 * MIN, finished: true } }]]);
  expect(m.step(s, { on: "complete" }, T + 10 * MIN)[1][0].record).toMatchObject({ focused: 10 * MIN, finished: false });
});

test("a break isn't focus, and ends by itself", () => {
  const [s] = walk([start, 0], [{ on: "pause", minutes: 5 }, 10]);
  expect([s.phase, m.left(s, 0), m.next(s)]).toEqual(["paused", 15 * MIN, T + 15 * MIN]);
  const [back, effects] = m.step(s, { on: "tick" }, T + 15 * MIN);
  expect(effects).toEqual([{ do: "back" }, { do: "enforce" }]);
  expect([back.ends, m.focused(back, T + 20 * MIN)]).toEqual([T + 30 * MIN, 15 * MIN]);
  const [open] = walk([start, 0], [{ on: "pause", minutes: null }, 10], [{ on: "tick" }, 500]);
  expect([open.phase, m.next(open)]).toEqual(["paused", null]);
  expect(m.step(open, { on: "resume" }, T + 500 * MIN)[0].ends).toBe(T + 515 * MIN);
});

test("sleep pauses and waking goes on, unless the user had paused", () => {
  const [s, effects] = walk([start, 0], [{ on: "sleep" }, 10], [{ on: "wake" }, 100]);
  expect([s.phase, s.ends, effects.length]).toEqual(["running", T + 115 * MIN, 1]);
  expect(walk([start, 0], [{ on: "pause", minutes: null }, 5], [{ on: "sleep" }, 10], [{ on: "wake" }, 100])[0].phase).toBe("paused");
});

test("extending, editing, passes and a session without a limit", () => {
  expect(walk([start, 0], [{ on: "extend", minutes: 15 }, 1])[0].ends).toBe(T + 40 * MIN);
  expect(walk([start, 0], [{ on: "extend", minutes: 9000 }, 0])[0].ends).toBe(T + 1440 * MIN);
  expect(walk([start, 0], [{ on: "pause", minutes: null }, 5], [{ on: "extend", minutes: 5 }, 6])[0].left).toBe(25 * MIN);
  expect(walk([start, 0], [{ on: "edit", setup: { ...setup, goal: "Read" } }, 1])[0].session.setup.goal).toBe("Read");
  const [s] = walk([start, 0], [{ on: "pass", what: "app:X", minutes: 5 }, 1], [{ on: "pass", what: "app:X", minutes: 5 }, 2]);
  expect([s.passes.length, m.next(s)]).toEqual([1, T + 7 * MIN]);
  expect(m.step(s, { on: "tick" }, T + 7 * MIN)).toEqual([{ ...s, passes: [] }, [{ do: "enforce" }]]);
  const [open] = walk([{ ...start, minutes: null }, 0], [{ on: "extend", minutes: 5 }, 900]);
  expect([open.ends, m.next(open), m.left(open, T)]).toEqual([null, null, null]);
});

test("every event is safe in every state, and a new session ends the old", () => {
  for (const e of ["pause", "resume", "complete", "tick", "sleep", "wake", "extend", "edit", "pass"]) expect(m.step(m.IDLE, { on: e, minutes: 5, setup }, T)).toEqual([m.IDLE, []]);
  expect(walk([start, 0], [start, 5])[1].map((e) => e.do)).toEqual(["over", "enforce"]);
  expect(walk([start, 0], [start, 50])).toMatchObject([{ session: { started: T + 50 * MIN } }, [{ record: { finished: true } }, {}]]);
});

test("lengths as typed", () => {
  const at = new Date(2026, 5, 1, 14, 0);
  const read = (t: string) => m.minutes(t, at);
  expect(["25", "25 min", "1h 30m", "1.5 hours", "2h", "90 minutes", "until 16:30", "until 4:30pm", "until 1pm"].map(read)).toEqual([25, 25, 90, 90, 120, 90, 150, 150, 1380]);
  expect(["", "no limit"].map(read)).toEqual([null, null]);
  expect(["soon", "0", "25h", "until 25:00", "until 13pm", "h"].map(read)).toEqual(Array(6).fill(undefined));
  expect([m.span(1), m.span(60 * MIN), m.span(65 * MIN)]).toEqual(["1 min", "1 h", "1 h 5 min"]);
});

test("websites match by host and path, never by a piece of a name", () => {
  expect(rules.sites("https://www.Reddit.com/, youtube.com/shorts  nope *.x.com reddit.com")).toEqual({ sites: ["reddit.com", "youtube.com/shorts", "x.com"], wrong: ["nope"] });
  const list = ["x.com", "youtube.com/shorts", "localhost:3000"];
  const hit = (u: string) => rules.ruleFor(u, list);
  expect(["https://x.com", "https://www.x.com/a?b", "http://mobile.x.com:8080/", "https://me:pw@x.com/", "https://youtube.com/shorts/1", "http://localhost:3000/a"].map(hit)).toEqual(["x.com", "x.com", "x.com", "x.com", "youtube.com/shorts", "localhost:3000"]);
  expect(["https://netflix.com", "https://a.com/?u=https://x.com", "https://youtube.com/shortsy", "https://youtube.com", "file:///x.com", "", "https://x.com.evil.org"].map(hit)).toEqual(Array(7).fill(undefined));
});

test("blocking names apps; allowing names the only ones, with browsers for websites", () => {
  const list = { apps: [{ name: "Steam", key: "com.valvesoftware.steam" }, { name: "X" }], sites: [] as string[] };
  const blocks = (mode: string, app: any, browser = false, l = list) => rules.blocksApp(mode, l, app, browser);
  expect([blocks("block", { name: "Steam" }), blocks("block", { name: "steam", key: "steam" }), blocks("block", { name: "Xcode" })]).toEqual([true, true, false]);
  expect([blocks("allow", { name: "X" }), blocks("allow", { name: "Mail" }), blocks("allow", { name: "Safari" }, true), blocks("allow", { name: "Safari" }, true, { ...list, sites: ["a.com"] })]).toEqual([false, true, true, false]);
  for (const name of ["Finder", "Blood Type", "System Settings", "plasmashell"]) expect(blocks("allow", { name })).toBe(false);
  expect([rules.blocksSite("allow", ["a.com"], "https://b.com/x"), rules.blocksSite("allow", ["a.com"], "https://a.com/x"), rules.blocksSite("allow", [], "https://b.com")]).toEqual(["b.com", undefined, undefined]);
});

// ---- the plugin itself, with a pretend computer

const running = (over: any = {}) => ({ phase: "running", session: { setup: { goal: "Write", mode: "block", categories: [], apps: [{ name: "Steam", key: "com.valvesoftware.steam" }], sites: ["reddit.com"], ...over }, started: Date.now() - MIN, focused: 0 }, since: Date.now() - MIN, ends: Date.now() + 20 * MIN, passes: [] });
const pretend = (o: { state?: any; tab?: string; banner?: any; prefs?: any; environment?: any; run?: (args: any[]) => any } = {}) => startFolder(FOLDER, {
  store: o.state ? { state: o.state } : {}, prefs: o.prefs, environment: { pluginPath: "/Users/demo/focus here", ...o.environment },
  answer(method, args) {
    if (method === "Process.Run") {
      const own = o.run && o.run(args);
      if (own) return own;
      const text = args[1].join(" ");
      return { status: 0, stderr: "", stdout: text.includes("return URL") ? `${o.tab || ""}\n` : text.includes("frontmostApplication") ? "9\ncom.apple.Notes\nNotes\n" : "" };
    }
    if (method === "Apps.Running") return [{ pid: 7, name: "Steam", path: "/Applications/Steam.app" }, { pid: 8, name: "Notes", path: "/x" }];
    if (method === "Banner.Show") return "banner" in o ? o.banner : null;
    if (method === "BloodType.Run" && args[0] === "actions") return { items: [{ action: "app:com.valvesoftware.steam", title: "Steam", path: "/Applications/Steam.app" }] };
    return null;
  },
});
type P = Awaited<ReturnType<typeof pretend>>;
const event = (p: P, name: string, bundleId: string, kind = "activated") => p.invoke({ kind: "task", id: "apps" }, { on: "app", kind, name, bundleId });
const settle = async (p: P) => { for (let i = 0; i < 20; i++) { await p.take(); await new Promise((r) => setTimeout(r, 2)); p.host.tick(); } };
const hides = (p: P) => p.called("Process.Run").filter((a) => a[1].join(" ").includes("a.hide"));

test("an app that is kept away is hidden, with a way past it", async () => {
  const p = await pretend({ state: running(), banner: "pass" });
  await event(p, "Notes", "com.apple.Notes");
  expect(hides(p).length).toBe(0);
  await event(p, "Steam", "com.valvesoftware.steam");
  await settle(p);
  expect(hides(p)[0][1].at(-1)).toBe("7");
  expect(p.called("Banner.Show")[0][0].title).toMatch(/^Steam is blocked until \d\d:\d\d$/);
  expect(p.store.state.passes[0].what).toBe("app:Steam");
  expect(p.called("BloodType.Run")).toContainEqual(["run", { action: "app:com.valvesoftware.steam" }]);
  await event(p, "Steam", "com.valvesoftware.steam");
  expect(hides(p).length).toBe(1);
  expect(p.called("Apps.Quit").length).toBe(0);
});

test("quits politely when asked to, but only apps that were named", async () => {
  const p = await pretend({ state: running(), prefs: { blocked: "Quit it" } });
  await event(p, "Steam", "com.valvesoftware.steam", "launched");
  expect(p.called("Apps.Quit")).toEqual([[7]]);
  const q = await pretend({ state: running({ mode: "allow" }), prefs: { blocked: "Quit it" } });
  await event(q, "Notes", "com.apple.Notes");
  expect([q.called("Apps.Quit").length, hides(q).length]).toEqual([0, 1]);
});

test("a blocked website's tab goes to the local page, its address as an argument", async () => {
  const p = await pretend({ state: running(), tab: "https://reddit.com/r/a?b=\"&c" });
  event(p, "Safari", "com.apple.Safari").catch(() => undefined);
  await settle(p);
  const sent = p.called("Process.Run").find((a) => a[1].join(" ").includes("on run argv"))!;
  expect(sent[1].length).toBe(3);
  const url = new URL(sent[1][2]);
  expect([url.protocol, url.pathname]).toEqual(["file:", "/Users/demo/focus%20here/blocked.html"]);
  expect(Object.fromEntries(new URLSearchParams(url.hash.slice(1)))).toMatchObject({ site: "reddit.com", goal: "Write", from: "https://reddit.com/r/a?b=\"&c" });
});

test("tabs are only read for a browser, during a session that names websites", async () => {
  const reads = (p: P) => p.called("Process.Run").filter((a) => a[1].join(" ").includes("return URL")).length;
  const p = await pretend({ state: running({ sites: [] }), tab: "https://reddit.com" });
  event(p, "Safari", "com.apple.Safari").catch(() => undefined);
  await settle(p);
  expect(reads(p)).toBe(0);
  const idle = await pretend();
  await idle.invoke({ kind: "task", id: "clock" }, { on: "start" });
  expect([idle.called("Process.Run").length, idle.contributions.tasks.map((t: any) => t.id)]).toEqual([0, ["clock"]]);
});

test("a refused permission is said once", async () => {
  const p = await pretend({ state: running(), run: (a) => a[1].join(" ").includes("return URL") && { status: 1, stdout: "", stderr: "Not authorized to send Apple events to Safari. (-1743)" } });
  await event(p, "Safari", "com.apple.Safari");
  await event(p, "Safari", "com.apple.Safari");
  expect(p.called("Notify.Show").length).toBe(1);
  expect((await p.render("session")).markdown).toContain("Automation");
});

test("starts from the form, survives a restart, and ends in the history", async () => {
  const p = await pretend();
  const wrong = await p.hook("start", "onSubmit", { goal: "Write", length: "soon", mode: "Block these", categories: [], apps: "Stem", sites: "nope" });
  expect(wrong).toEqual({ reload: true });
  expect((await p.render("start")).fields.filter((f: any) => f.error).map((f: any) => f.id)).toEqual(["length", "apps", "sites"]);
  await p.hook("start", "onSubmit", { goal: "Write", length: "25", mode: "Block these", categories: ["Games"], apps: "steam", sites: "reddit.com" });
  await settle(p);
  expect(p.store.state).toMatchObject({ phase: "running", session: { setup: { categories: ["games"], apps: [{ name: "Steam", key: "com.valvesoftware.steam" }], sites: ["reddit.com"] } } });
  expect(hides(p)[0][1].at(-1)).toBe("7");
  const late = structuredClone(p.store.state);
  late.ends = Date.now() - MIN;
  const q = await pretend({ state: late });
  const { next } = await q.invoke({ kind: "task", id: "clock" }, { on: "start" });
  expect([next, q.store.state.phase, q.store.history.length, q.store.history[0].finished]).toEqual([null, "idle", 1, true]);
  expect(q.called("Notify.Show")[0][0]).toBe("Focus Session Complete");
});

test("Linux looks at the window in front, minimizes it, and says websites aren't blocked", async () => {
  const p = await pretend({ state: running(), environment: { platform: "linux" }, run: ([tool, args]) => tool === "kdotool" ? { status: 1, stdout: "", stderr: "" } : { status: 0, stderr: "", stdout: args[1] === "getwindowpid" ? "7\n" : "steam\n" } });
  p.invoke({ kind: "task", id: "clock" }, { on: "start" });
  await settle(p);
  expect(p.called("Process.Run").some((a) => a[0] === "xdotool" && a[1][1] === "windowminimize")).toBe(true);
  const form = await p.render("start");
  expect([form.fields.some((f: any) => f.id === "sites"), form.fields.at(-1).text]).toEqual([false, expect.stringContaining("extension")]);
});
