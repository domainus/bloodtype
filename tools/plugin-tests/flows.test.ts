import { afterAll, expect, test } from "bun:test";
import { chmodSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { load } from "./host";

const plugins = join(import.meta.dir, "../../plugins");
const tick = () => Bun.sleep(5);

// Dictation, with a stand-in ffmpeg and whisper-cli on the PATH: no microphone, no model.
const box = mkdtempSync(join(tmpdir(), "dictation-flow-"));
afterAll(() => rmSync(box, { recursive: true, force: true }));
const program = (name: string, text: string) => {
  writeFileSync(join(box, name), `#!/bin/sh\n${text}\n`);
  chmodSync(join(box, name), 0o755);
};
program("ffmpeg", `for f; do :; done; echo audio >"$f"; trap 'exit 0' INT; while :; do sleep 0.05; done`);
writeFileSync(join(box, "model.bin"), "");

function dictation(prefs: Record<string, unknown> = {}) {
  const said: string[] = [];
  const pasted: string[] = [];
  const support = mkdtempSync(join(box, "support "));
  const p = load(`${plugins}/dictation/init.js`, {
    Environment: { Get: () => ({ platform: "macos", supportPath: support }) },
    Process: { Run: async (cmd: string, args: string[]) => {
      const r = Bun.spawnSync([cmd, ...args], { env: { ...process.env, PATH: `${box}:/usr/bin:/bin` } });
      return { status: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
    } },
    HUD: { Show: (t: string) => said.push(t) },
    Paste: { Text: async (t: string) => void pasted.push(t) },
    Clipboard: { WriteText: async (t: string) => void pasted.push(`copied ${t}`) },
    Notify: { Show: async (t: string) => void said.push(t) },
    BloodType: { Run: async (c: string) => (c === "ai.ask" ? { text: "Tidy." } : {}) },
  }, { model: join(box, "model.bin"), ...prefs });
  return { ...p, said, pasted, left: () => readdirSync(support), toggle: () => p.command("dictate").run({}) };
}

test("dictation: record, stop, paste, and no audio stays", async () => {
  program("whisper-cli", `[ -s "$4" ] && echo " Hello there. [BLANK_AUDIO]"`);
  const d = dictation();
  await d.toggle();
  expect(d.said.at(-1)).toContain("Listening");
  expect(d.store.get("until")).toBeGreaterThan(Date.now());
  // The recorder is found again by a plugin that was loaded anew, and cleared by nobody.
  await d.task("limit").run({ on: "start" });
  await d.toggle();
  expect(d.pasted).toEqual(["Hello there."]);
  expect(d.store.get("history")[0].text).toBe("Hello there.");
  expect(d.left()).toEqual(["audio"]);
  expect(readdirSync(join(box, readdirSync(box).find((f) => f.startsWith("support"))!, "audio"))).toEqual([]);
});

test("dictation: Whisper failing says so and still deletes the audio", async () => {
  program("whisper-cli", "echo 'bad model' >&2; exit 3");
  const d = dictation({ keep: false });
  await d.toggle();
  await d.toggle();
  expect(d.said.at(-1)).toContain("bad model");
  expect(d.pasted).toEqual([]);
  expect(d.left()).toEqual(["audio"]);
});

test("dictation: at its limit the text is copied, not pasted; cancel throws it away", async () => {
  program("whisper-cli", "echo um hello");
  const d = dictation({ clean: true, keep: false });
  await d.toggle();
  d.store.set("until", Date.now() - 1);
  await d.task("limit").run({ on: "next" });
  while (d.said.length < 2) await tick();
  expect(d.pasted).toEqual(["copied Tidy."]);
  expect(d.store.has("history")).toBe(false);
  await d.toggle();
  await d.command("cancel").run({});
  expect(d.left()).toEqual([]);
  expect(d.pasted.length).toBe(1);
});

test("dictation: without a model it opens its setup", async () => {
  expect(await dictation({ model: "/nowhere.bin" }).toggle()).toEqual({ push: "setup" });
});

test("AI commands: a command's own model is used and the user's comes back", async () => {
  let model = "a/user";
  const asked: any[] = [];
  const p = load(`${plugins}/ai-commands/init.js`, {
    Selection: { Get: async () => "teh cat" },
    BloodType: { Run: async (c: string, args: any) => {
      if (c === "ai.models") return { models: ["a/default", "a/user", "b/other"].map((id) => ({ id, picked: id === model, default: id === "a/default" })) };
      if (c === "ai.model") return void (model = args.model === "default" ? "a/default" : args.model);
      asked.push({ model, ...args });
      return { text: "the cat" };
    } },
  });
  p.store.set("commands", [{ id: "own", name: "Own", icon: "x", prompt: "Fix {selection}", instructions: "", model: "b/other", output: "show" }]);
  const nav = await p.items("commands").run("own");
  const shown = await p.view("answer").render(nav.props);
  await p.view("answer").render(nav.props);
  expect(shown.markdown).toBe("the cat");
  expect(shown.actions[0]).toMatchObject({ kind: "Paste", title: "Replace Selection", content: "the cat" });
  expect(asked).toHaveLength(1);
  expect(asked[0]).toMatchObject({ model: "b/other", bare: true });
  expect(model).toBe("a/user");
});

test("automations: a due one runs once, keeps its answer and moves on", async () => {
  const asked: any[] = [];
  const p = load(`${plugins}/automations/init.js`, {
    Notify: { Show: async () => {} },
    BloodType: { Run: async (c: string, args: any) => {
      if (c === "calc") return { answer: "Thu 24 Dec 2026, 10:00" };
      if (c === "ai.ask") asked.push(args);
      return { text: "Answer" };
    } },
  });
  const now = Date.now();
  const one = { prompt: "Hi", tools: false, paused: false };
  p.store.set("automations", [
    { ...one, id: "a", name: "A", schedule: { kind: "every", ms: 3600e3 }, next: now - 5 },
    { ...one, id: "b", name: "B", schedule: { kind: "once", when: now - 5, label: "" }, next: now - 5, tools: true },
    { ...one, id: "c", name: "C", schedule: { kind: "every", ms: 60e3 }, next: now - 5, paused: true },
    { ...one, id: "d", name: "D", schedule: { kind: "every", ms: 7200e3 }, next: now + 7200e3, running: now - 9e5 },
  ]);
  const { next } = await p.task("schedule").run({ on: "next" });
  await tick();
  expect(Math.abs(next - now - 3600e3)).toBeLessThan(1000);
  expect(asked.map((a) => a.bare)).toEqual([true, false]);
  expect(p.store.get("results").map((r: any) => [r.name, r.failed]).sort()).toEqual([["A", false], ["B", false], ["D", true]]);
  expect(p.store.get("automations")[1]).toMatchObject({ next: null, paused: true, running: 0 });
});

test("weather: the card is set up from itself, and a place looked up first can become yours", async () => {
  const hour = { time: ["2026-12-24T16:00"], temperature_2m: [6], precipitation_probability: [0], weather_code: [3], is_day: [1] };
  const day = { time: ["2026-12-24"], weather_code: [3], temperature_2m_max: [8], temperature_2m_min: [6], precipitation_sum: [0], precipitation_probability_max: [0], sunrise: ["2026-12-24T08:16"], sunset: ["2026-12-24T15:56"] };
  const forecast = { current: { time: "2026-12-24T16:30", temperature_2m: 6, apparent_temperature: 4, relative_humidity_2m: 92, wind_speed_10m: 2, weather_code: 3, is_day: 1 }, hourly: hour, daily: day };
  const found = { results: [{ name: "Berlin", admin1: "State of Berlin", country: "Germany", latitude: 52.5, longitude: 13.4 }] };
  const Http = { Fetch: async (url: string) => ({ status: 200, body: JSON.stringify(url.includes("geocoding") ? found : forecast) }) };
  const w = load(`${plugins}/weather/init.js`, { Http, Toast: { Show() {} } });
  // What ↵ on the card opens takes a city's name, and so does the command.
  expect((await w.widget("weather").render()).actions[0]).toMatchObject({ kind: "Push", view: "places" });
  expect(await w.command("weather").run({ arguments: { place: "" } })).toMatchObject({ push: "places" });
  expect((await w.view("places").onSearch("Berlin")).items[0].title).toBe("Berlin");
  // Looked up by name: nothing is kept, and keeping it is what ↵ does.
  const { props } = await w.command("weather").run({ arguments: { place: "berlin" } });
  expect(w.store.has("place")).toBe(false);
  expect((await w.view("forecast").render(props)).actions[0].id).toBe("home");
  w.view("places").onAction("show", "0", {});
  expect(await w.widget("weather").render()).toMatchObject({ title: "Berlin", value: "6°" });
  expect((await w.view("forecast").render(props)).actions[0].kind).toBe("Copy");
});
