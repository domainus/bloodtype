import { expect, test } from "bun:test";
import { join } from "node:path";
import { startFolder } from "../raycast/test/harness";

const FOLDER = join(import.meta.dir, "../../plugins/window-management");
const custom = require(join(FOLDER, "custom.js"));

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

test("Linux says what it can't do and moves nothing", async () => {
  const plugin = await startFolder(FOLDER, { environment: { platform: "linux" }, store: { layouts: [{ id: "l", name: "Write", windows: [] }] } });
  expect((await plugin.render("save-layout")).markdown).toContain("on Linux yet");
  await plugin.invoke({ kind: "group", id: "layouts" }, "l");
  await plugin.take();
  expect(plugin.called("HUD.Show")[0][0]).toContain("on Linux yet");
});
