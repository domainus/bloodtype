import { expect, test } from "bun:test";
import { join } from "node:path";
import { startFolder } from "../raycast/test/harness";

const FOLDER = join(import.meta.dir, "../../plugins/auto-quit");
const idle = require(join(FOLDER, "idle.js"));

const MIN = 60000;
const rule = (key: string, minutes: number) => ({ name: key, key, path: `/Applications/${key}.app`, minutes });
const A = rule("a", 5), B = rule("b", 10), both = new Set(["a", "b"]);
/** Looks once a minute from minute `from` to `to`; returns what was due, and when. */
function minutes(w: any, from: number, to: number, running = both) {
  const due: string[] = [];
  for (let t = from; t <= to; t++) { const [next, now] = idle.look(w, [A, B], running, t * MIN); w = next; due.push(...now.map((r: any) => `${r.key}@${t}`)); }
  return { w, due };
}

test("an app is due after its own time, then not again until as long has passed", () => {
  expect(minutes(idle.begin(0), 0, 11).due).toEqual(["a@5", "a@10", "b@10"]);
});

test("the app in front is never due, and counts from when it was left", () => {
  let { w, due } = minutes(idle.front(idle.begin(0), "a", 0), 0, 9);
  expect(due).toEqual([]);
  w = idle.front(w, null, 9.5 * MIN);
  expect(minutes(w, 10, 15).due).toEqual(["b@10", "a@15"]);
});

test("sleep isn't idle time", () => {
  const { w } = minutes(idle.begin(0), 0, 3);
  expect(minutes(w, 500, 503).due).toEqual(["a@501"]);
  // Waking with an event before the first look is the same.
  expect(minutes(idle.front(w, "b", 500 * MIN), 500, 501).due).toEqual(["a@501"]);
  // A clock set back doesn't make anything due early or never.
  expect(minutes(w, -100, -95).due).toEqual(["a@-98"]);
});

test("an app that quit or just started has its whole time", () => {
  const { w } = minutes(idle.begin(0), 0, 4);
  const gone = minutes(w, 5, 5, new Set(["b"])).w;
  expect(gone.seen.a).toBeUndefined();
  expect(minutes(gone, 6, 11).due).toEqual(["b@10", "a@11"]);
  expect(["5 Minutes", "1 Hour", "8 Hours"]).toEqual([5, 60, 480].map(idle.span));
});

test("a sound counts for the app, its helpers, and Safari for web pages", () => {
  expect(["com.google.Chrome", "com.apple.Safari", "com.apple.Music", "com.google"].map((k) => idle.uses(k, ["com.google.Chrome.helper", "com.apple.WebKit.GPU"]))).toEqual([true, true, false, true]);
});

// ---- the plugin, with a pretend computer

const NOTES = { name: "Notes", key: "com.apple.Notes", path: "/System/Applications/Notes.app", minutes: 5 };
const CATALOG = [["Finder", "com.apple.finder"], ["Blood Type", "app.bloodtype.BloodType"], ["Terminal", "com.apple.Terminal"], ["Notes", "com.apple.Notes"]].map(([title, id]) => ({ title, action: `app:${id}`, path: `/System/Applications/${title}.app` }));
const pretend = (o: { rules?: any[]; front?: string; confirm?: boolean; platform?: string; status?: number; sound?: string[] } = {}) => startFolder(FOLDER, {
  store: o.rules ? { rules: o.rules } : {}, environment: { platform: o.platform || "macos" },
  answer(method) {
    if (method === "Apps.Running") return [{ pid: 7, name: "Notes", path: NOTES.path }, { pid: 8, name: "Mail", path: "/System/Applications/Mail.app" }];
    if (method === "Process.Run") return { status: o.status || 0, stdout: `${o.front || "8"}\n`, stderr: "" };
    if (method === "Apps.UsingSound") return o.sound || [];
    if (method === "BloodType.Run") return { items: CATALOG };
    if (method === "Alert.Confirm") return !!o.confirm;
    return null;
  },
});
type P = Awaited<ReturnType<typeof pretend>>;
/** One look a minute for `n` minutes, the clock moved by hand. */
async function pass(p: P, n: number) {
  const real = Date.now, base = real();
  try {
    for (let i = 1; i <= n; i++) {
      Date.now = () => base + i * MIN;
      p.host.invoke(9000 + i, { kind: "task", id: "check" }, [{ on: "every" }]);
      for (let k = 0; k < 8; k++) await p.take();
    }
  } finally { Date.now = real; }
}

test("asks an idle app to quit, by nothing but its process, and only the picked one", async () => {
  const p = await pretend({ rules: [NOTES] });
  await pass(p, 4);
  expect(p.called("Apps.Quit")).toEqual([]);
  expect(p.called("Process.Run")).toEqual([]);
  await pass(p, 6);
  expect(p.called("Apps.Quit")).toEqual([[7]]);
});

test("an app found in front at the last moment stays, and so does everything when that can't be told", async () => {
  const p = await pretend({ rules: [NOTES], front: "7" });
  await pass(p, 9);
  expect([p.called("Process.Run").length, p.called("Apps.Quit").length]).toEqual([1, 0]);
  const q = await pretend({ rules: [NOTES], status: 1 });
  await pass(q, 6);
  expect([q.called("Process.Run").length, q.called("Apps.Quit").length]).toEqual([1, 0]);
});

test("nothing runs until an app is picked, nor after the last is removed", async () => {
  const p = await pretend();
  const tasks = () => (p.contributions.tasks || []).map((t: any) => t.id);
  expect(tasks()).toEqual([]);
  expect((await p.render("add")).sections[0].items.map((i: any) => i.title)).toEqual(["Notes", "Terminal"]);
  expect(await p.hook("add", "onAction", "time-60", "com.apple.Notes")).toEqual({ pop: true });
  await p.take();
  expect(tasks()).toEqual(["front", "check"]);
  expect((await p.render("apps")).items[0]).toMatchObject({ title: "Notes", subtitle: "After 1 Hour", accessories: [{ text: "Quits in 60 min" }] });
  await p.hook("apps", "onAction", "time-5", "com.apple.Notes");
  expect(p.store.rules[0].minutes).toBe(5);
  await p.hook("apps", "onAction", "remove", "com.apple.Notes");
  await p.take();
  expect(tasks()).toEqual([]);
});

test("a terminal is asked about first", async () => {
  const p = await pretend();
  await p.hook("add", "onAction", "time-30", "com.apple.Terminal");
  expect(p.store.rules).toBeUndefined();
  const q = await pretend({ confirm: true });
  await q.hook("add", "onAction", "time-30", "com.apple.Terminal");
  expect(q.store.rules[0].name).toBe("Terminal");
});

test("Linux says it can't, and listens to nothing", async () => {
  const p = await pretend({ rules: [NOTES], platform: "linux" });
  expect((await p.render("apps")).emptyView.title).toBe("Not on Linux Yet");
  expect(p.contributions.tasks || []).toEqual([]);
});

test("an app that plays or records stays, and has its whole time again", async () => {
  const sound = ["com.apple.Notes"];
  const p = await pretend({ rules: [NOTES], sound });
  await pass(p, 10);
  expect(p.called("Apps.UsingSound").length).toBeGreaterThan(0);
  expect(p.called("Apps.Quit")).toEqual([]);
});

test("an app's row opens its times, and picking one saves the rule", async () => {
  const p = await pretend({});
  const props = { app: { action: "app:com.apple.Notes", name: "Notes", path: NOTES.path } };
  const items = async () => (await p.render("app", props)).items;
  expect((await items()).map((i: any) => i.id)).not.toContain("off");
  await p.hook("app", "onAction", "time-60", "time-60", props);
  expect(p.store.rules).toEqual([{ ...NOTES, minutes: 60 }]);
  expect((await items()).at(-1).id).toBe("off");
  await p.hook("app", "onAction", "off", "off", props);
  expect(p.store.rules).toEqual([]);
  const finder = { app: { action: "app:com.apple.finder", name: "Finder", path: "/x" } };
  expect((await p.render("app", finder)).emptyView.description).toBe("Finder is never quit by itself.");
});
