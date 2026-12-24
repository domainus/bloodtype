import { expect, test } from "bun:test";
import { join } from "node:path";
import { startFolder } from "../raycast/test/harness";

const FOLDER = join(import.meta.dir, "../../plugins/window-management");
const custom = require(join(FOLDER, "custom.js"));
const engine = require(join(FOLDER, "engine.js"));

const screen = (id: number, x: number, w: number, h: number) => ({ id, frame: { x, y: 0, w, h }, visible: { x, y: 25, w, h: h - 25 } });
const ONE = [screen(1, 0, 1000, 825)];
const TWO = [screen(1, 0, 1000, 825), screen(2, -2000, 2000, 1025)];
const win = (pid: number, app: string, title: string, frame: any, more = {}) => ({ pid, index: 0, id: pid * 10, app, title, frame, minimized: false, fullscreen: false, ...more });
const spec = (more: any) => ({ width: "", height: "", position: "Center", x: "", y: "", display: custom.SAME, ...more });
const at = { x: 100, y: 125, w: 400, h: 300 };

test("lengths are points or a share", () => {
  expect(custom.length("50%")).toEqual({ value: 50, share: true });
  expect(custom.length(" 800 px ")).toEqual({ value: 800, share: false });
  expect(custom.length("-10%")).toEqual({ value: -10, share: true });
  expect(custom.length("half")).toBeUndefined();
  expect(custom.problems({ width: "0", height: "120%", x: "a", y: "-5%" })).toEqual({ width: "More than zero", height: "At most 100%", x: "Points or a percentage: 800 or 50%" });
});

test("a custom size lands at its position, offset and display", () => {
  const place = (s: any, screens = ONE) => custom.placement(spec(s), at, screens).frame;
  expect(place({ width: "50%", height: "100%", position: "Left" })).toEqual({ x: 0, y: 25, w: 500, h: 800 });
  expect(place({ width: "600", height: "400", position: "Bottom Right", x: "-5%", y: "-10" })).toEqual({ x: 350, y: 415, w: 600, h: 400 });
  expect(place({ position: "Top" })).toEqual({ x: 300, y: 25, w: 400, h: 300 });
  expect(place({ width: "5000" }).w).toBe(1000);
  expect(place({ width: "50%", height: "50%", position: "Top Left", display: "Display 1" }, TWO)).toEqual({ x: -2000, y: 25, w: 1000, h: 500 });
  // A display that is gone gives way to the main one.
  expect(place({ position: "Top Left", display: "Display 4" }, TWO)).toEqual({ x: 0, y: 25, w: 400, h: 300 });
  expect(custom.placement(spec({ position: "Top" }), at, ONE).resizes).toBe(false);
});

test("captured windows go back to where they were", () => {
  const frames = [{ x: 0, y: 25, w: 333, h: 800 }, { x: -1500, y: 125, w: 777, h: 511 }];
  const windows = [win(1, "Safari", "A", frames[0]), win(2, "Mail", "B", frames[1]), win(3, "X", "", at, { minimized: true }), win(9, "Blood Type", "", at), win(4, "Tiny", "", { x: 0, y: 25, w: 20, h: 20 })];
  const slots = custom.capture(windows, TWO, [{ pid: 1, name: "Safari", path: "/Applications/Safari.app" }], 9);
  expect(slots.map((s: any) => [s.app, s.display])).toEqual([["Safari", "Main Display"], ["Mail", "Display 1"]]);
  expect(slots.map((s: any) => custom.placement(s, at, TWO).frame)).toEqual(frames);
});

test("windows match by title, then order", () => {
  const w = [win(1, "S", "a", at), win(1, "S", "b", at), win(1, "S", "c", at)];
  const titles = (slots: any[]) => custom.match(slots, w).map((x: any) => x && x.title);
  expect(titles([{ title: "zzz" }, { title: "a" }])).toEqual(["b", "a"]);
  expect(titles([{ title: "" }, { title: "c" }, { title: "" }, { title: "" }])).toEqual(["a", "c", "b", undefined]);
});

test("a layout opens what isn't running, waits, and moves only its own windows", async () => {
  let opened = 0;
  const left = { width: "50%", height: "100%", position: "Left", x: "", y: "", display: custom.MAIN };
  const plugin = await startFolder(FOLDER, {
    store: { layouts: [{ id: "l", name: "Write", windows: [{ app: "Safari", title: "", ...left }, { app: "Notes", title: "", ...left, position: "Right" }, { app: "Gone", title: "", ...left }] }] },
    answer(method, args) {
      if (method === "Accessibility.Granted") return true;
      if (method === "Windows.Screens") return ONE;
      const notes = opened > 0 && opened++ > 1;
      if (method === "Apps.Running") return [{ pid: 1, name: "Safari" }, { pid: 3, name: "Other" }, ...(notes ? [{ pid: 2, name: "Notes" }] : [])];
      if (method === "Windows.List") return [win(1, "Safari", "a", at), win(3, "Other", "o", at), ...(notes ? [win(2, "Notes", "n", at)] : [])];
      if (method === "Windows.Move") return args[1];
      if (method === "BloodType.Run" && args[0] === "actions") return { items: [{ action: "app:notes", title: "Notes", path: null }, { action: "app:safari", title: "Safari", path: null }] };
      if (method === "BloodType.Run" && args[0] === "run") opened = 1;
      return null;
    },
  });
  expect(plugin.contributions.groups.find((g: any) => g.id === "layouts").items[0].title).toBe("Write");
  expect(await plugin.invoke({ kind: "group", id: "layouts" }, "l")).toEqual({ close: true });
  for (let i = 0; i < 300 && !plugin.called("HUD.Show").length; i++) { await new Promise((r) => setTimeout(r, 10)); plugin.host.tick(); await plugin.take(); }
  expect(plugin.called("BloodType.Run").filter((a) => a[0] === "run")).toEqual([["run", { action: "app:notes" }]]);
  expect(plugin.called("Windows.Move").map((a) => [a[0].app, a[1].x]).sort()).toEqual([["Notes", 500], ["Safari", 0]]);
  expect(plugin.called("Windows.Focus").map((a) => a[0].app)).toEqual(["Notes", "Safari"]);
  expect(plugin.called("HUD.Show")).toEqual([["Write: Gone not installed"]]);
});

/** The plugin with one window in front, on `screens`. */
const over = (front: any, answers: Record<string, any> = {}, options: any = {}) => startFolder(FOLDER, {
  ...options,
  answer(method, args) {
    if (method in answers) return typeof answers[method] === "function" ? answers[method](args) : answers[method];
    if (method === "Accessibility.Granted") return true;
    if (method === "Windows.Screens") return ONE;
    if (method === "Windows.Focused") return front;
    if (method === "Windows.Move") return args[1];
    return null;
  },
});
const command = (id: string, args = {}) => [{ kind: "command", id: `window-management.${id}` }, { arguments: args }] as const;

test("fourths and sixths tile the display", () => {
  const place = (command: string) => engine.placement({ command, window: at, screens: ONE, gap: 0, step: 0, cycle: "off", wraps: true, keepsProportions: true }).frame;
  expect(["first-fourth", "second-fourth", "third-fourth", "last-fourth"].map((c) => place(c).x)).toEqual([0, 250, 500, 750]);
  expect(place("bottom-center-sixth")).toEqual({ x: 333, y: 425, w: 334, h: 400 });
  expect(place("top-right-sixth")).toEqual({ x: 667, y: 25, w: 333, h: 400 });
  expect(custom.fromBuiltIn("last-fourth")).toEqual({ width: "25%", height: "100%", position: "Top Left", x: "75%", y: "", display: custom.SAME });
  expect(custom.fromBuiltIn("maximize")).toBeUndefined();
});

test("a window takes the size and the place typed", async () => {
  const p = await over(win(1, "Safari", "a", at));
  await p.invoke(...command("resize-window", { width: "640", height: "480" }));
  await p.invoke(...command("move-window", { position: "-20, 60" }));
  await p.invoke(...command("move-window", { position: "left" }));
  expect(p.called("Windows.Move").map((a) => [a[1], a[2].resize])).toEqual([[{ x: 100, y: 125, w: 640, h: 480 }, true], [{ x: -20, y: 60, w: 400, h: 300 }, false]]);
  expect(p.called("HUD.Show")[0][0]).toContain("100,100");
});

test("the grid fills the part picked, unless another window came forward", async () => {
  let front = win(1, "Safari", "a", at);
  const picks: any[] = [{ x: 3, y: 0, w: 3, h: 2 }, null, { x: 0, y: 0, w: 1, h: 1 }];
  const p = await over(null, { "Windows.Focused": () => front, "Windows.PickRegion": () => { const pick = picks.shift(); if (!picks.length) front = win(2, "Mail", "b", at); return pick; } }, { prefs: { gap: "8" } });
  for (let i = 0; i < 3; i++) await p.invoke(...command("grid"));
  expect(p.called("Windows.PickRegion")[0]).toEqual([ONE[0].visible, 6, 4]);
  expect(p.called("Windows.Move").map((a) => a[1])).toEqual([{ x: 504, y: 33, w: 488, h: 388 }]);
  expect(p.called("HUD.Show")).toEqual([["Focused window changed"]]);
});

test("Minimize on This Display leaves other displays alone", async () => {
  const windows = [win(1, "A", "", at), win(2, "B", "", { ...at, x: -900 }), win(3, "C", "", at, { minimized: true }), win(4, "D", "", at)];
  const p = await over(windows[0], { "Windows.Screens": TWO, "Windows.List": windows });
  await p.invoke(...command("minimize-display"));
  expect(p.called("Windows.Minimize").map((a) => a[0].app)).toEqual(["A", "D"]);
});

test("a layout opens its file in a new window and closes the others once told to", async () => {
  let told = false;
  const left = { width: "50%", height: "100%", position: "Left", x: "", y: "", display: custom.MAIN };
  const windows = () => [win(1, "Safari", "old", at), win(3, "Other", "o", at), ...(told ? [{ ...win(1, "Safari", "new", at), id: 77 }] : [])];
  const p = await over(null, {
    "Apps.Running": [{ pid: 1, name: "Safari" }, { pid: 3, name: "Other" }],
    "Windows.List": windows,
    "Open.With": () => { told = true; return null; },
    "Alert.Confirm": true,
    "BloodType.Run": (args: any) => args[0] === "status" ? { pid: 99 } : { items: [] },
  }, { store: { layouts: [{ id: "l", name: "Read", others: "close", windows: [{ app: "Safari", title: "", open: "https://a.b", ...left }] }] } });
  await p.invoke({ kind: "group", id: "layouts" }, "l");
  for (let i = 0; i < 300 && p.called("Windows.Close").length < 2; i++) { await new Promise((r) => setTimeout(r, 10)); p.host.tick(); await p.take(); }
  expect(p.called("Open.With")).toEqual([["https://a.b", "Safari"]]);
  expect(p.called("Windows.Move").map((a) => a[0].title)).toEqual(["new"]);
  expect(p.called("Alert.Confirm")[0][0].title).toBe("Close 2 other windows?");
  expect(p.called("Windows.Close").map((a) => a[0].title)).toEqual(["old", "o"]);
});

test("a layout's window can start from a quicklink, by its name", async () => {
  const links = [{ action: "item:quicklinks/links/7", title: "Team Board", path: null }];
  const p = await over(null, { "BloodType.Run": (args: any) => (args[0] === "actions" ? { items: args[1].prefix === "item:quicklinks/links/" ? links : [{ action: "app:s", title: "Safari", path: null }] } : {}) },
    { store: { layouts: [{ id: "l", name: "Read", windows: [] }] } });
  const slot = (open: string) => p.hook("slot", "onSubmit", { app: "Safari", title: "", width: "50%", height: "", position: "Left", open }, { id: "l" });
  expect(await slot("Nowhere")).toEqual({ reload: true });
  expect(await slot("team board")).toEqual({ pop: true });
  expect(p.store.layouts[0].windows[0].open).toBe("team board");
});

test("Plasma moves windows between desktops, and other desktops say why nothing moves", async () => {
  const linux = { environment: { platform: "linux" } };
  const p = await over(win(1, "Kate", "a", at), { "Windows.MoveToDesktop": (args: any) => args[1] < 0 }, linux);
  expect(p.contributions.commands.some((c: any) => c.id.endsWith(".grid"))).toBe(false);
  await p.invoke(...command("previous-desktop"));
  await p.invoke(...command("next-desktop"));
  expect(p.called("Windows.MoveToDesktop").map((a) => a[1])).toEqual([-1, 1]);
  expect(p.called("HUD.Show")).toEqual([["No next desktop"]]);
  const gnome = await over(null, { "Windows.Focused": () => new Error("needs KDE Plasma") }, linux);
  await gnome.invoke(...command("left-half"));
  expect(gnome.called("HUD.Show")[0][0]).toContain("needs KDE Plasma");
});
