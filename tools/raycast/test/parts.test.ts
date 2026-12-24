// What an extension adds besides commands: AI tools, widgets, and its menu in the menu bar.
import { expect, test } from "bun:test";
import { build } from "../src/build";
import { toolInput } from "../src/tool-input";
import { extension, Programs, start, startBun } from "./harness";

test("a tool's input is read from its type", () => {
  expect(toolInput(`
    enum X { A }
    type Kind = "song" | "album";
    interface Input {
      /** What to look for. */
      query: string;
      // How many,
      // at most.
      limit?: number,
      kind: Kind; tags: string[]; at?: { lat: number } | null; odd: Map<string, number>["x"];
    }
    export default async function tool({ query }: Input) {}`).properties).toMatchObject({ query: { type: "string" }, kind: { enum: ["song", "album"] }, tags: { type: "array" }, odd: {} });
  expect(toolInput(`
    type Kind = "song" | "album";
    type Input = {
      /** What to look for. */
      query: string;
      // How many,
      // at most.
      limit?: number,
      kind: Kind; tags: string[]; at?: { lat: number } | null; self?: Input
    };
    const tool = async (input: Input) => input;
    export default tool;`)).toEqual({
    type: "object", required: ["query", "kind", "tags"],
    properties: {
      query: { type: "string", description: "What to look for." }, limit: { type: "number", description: "How many, at most." }, kind: { type: "string", enum: ["song", "album"] },
      tags: { type: "array", items: { type: "string" } }, at: { type: "object", properties: { lat: { type: "number" } }, required: ["lat"] }, self: {},
    },
  });
  expect(toolInput("export default async function () {}")).toBeUndefined();
  expect(toolInput(`export default (q: string) => q`)).toEqual({ type: "string" });
});

const PARTS = {
  tools: [
    { name: "delete-note", title: "Delete Note", description: "Deletes a note.", preferences: [{ name: "loud", type: "checkbox", title: "Loud", default: true }] },
    { name: "find", title: "Find", description: "Finds notes." },
  ],
  widgets: [{ name: "next", title: "Next", description: "What comes next.", interval: "5m" }, { name: "bare", title: "Bare", description: "Nothing at all." }],
  commands: [{ name: "bar", title: "Bar", mode: "menu-bar", interval: "10m" }],
  ai: { instructions: "Ask before you delete." },
};
const FILES = {
  "src/tools/delete-note.ts": `import { Action, getPreferenceValues, Tool } from "@raycast/api"; import { writeLog } from "../log";
    type Input = { /** Its id. */ id: string };
    export const confirmation: Tool.Confirmation<Input> = async (input) => input.id === "draft" ? undefined : { style: Action.Style.Destructive, message: "Delete it?", info: [{ name: "Note", value: input.id }, { name: "None", value: undefined }] };
    export default async function (input: Input) { writeLog(input.id); if (input.id === "gone") throw new Error("No such note"); return { deleted: input.id, loud: getPreferenceValues().loud }; }`,
  "src/log.ts": `export const writeLog = (t: string) => console.log("deleting " + t);`,
  "src/tools/find.ts": `export default () => ["a", "b"];`,
  "src/widgets/next.tsx": `import { Action, ActionPanel, LocalStorage, Widget } from "@raycast/api"; import { usePromise } from "@raycast/utils";
    export default function Next() {
      const { data, isLoading, revalidate } = usePromise(async () => (await LocalStorage.getItem("n")) || "0");
      return <Widget.Stats isLoading={isLoading} actions={<ActionPanel><Action title="Add" onAction={async () => { await LocalStorage.setItem("n", String(Number(data) + 1)); }} /><Action.OpenInBrowser url="https://a.example/" /></ActionPanel>}>
        {data && <Widget.Stats.Item id="n" title="Notes" value={data} fraction={0.5} />}<Widget.EmptyState title="None" />
      </Widget.Stats>;
    }`,
  "src/widgets/bare.tsx": `export default () => null;`,
  "src/bar.tsx": `import { LocalStorage, MenuBarExtra } from "@raycast/api"; import { usePromise } from "@raycast/utils";
    export default function Bar() { const { data = "0" } = usePromise(async () => (await LocalStorage.getItem("b")) || "0");
      return <MenuBarExtra title={"N " + data} tooltip="Notes"><MenuBarExtra.Item title="Idle" /><MenuBarExtra.Section title="Do"><MenuBarExtra.Item title="Add" onAction={async () => { await LocalStorage.setItem("b", "1"); }} /></MenuBarExtra.Section></MenuBarExtra>; }`,
};

for (const way of ["sandbox", "bun"] as const) {
  test(`tools, widgets and the menu bar, in the ${way}`, async () => {
    const built = await build(extension(PARTS, FILES), { way });
    expect(built.permissions).toContain("menubar");
    const world: any = { prefs: { "menubar.bar": true } };
    const p = way === "bun" ? await startBun(built, world, new Programs()) : await start(built, world);
    await p.take();
    const { tools, widgets, tasks } = p.contributions;
    expect(tools.map((t: any) => [t.id, t.asks, t.instructions])).toEqual([["delete-note", true, "Ask before you delete."], ["find", false, null]]);
    expect(tools[0].input).toEqual({ type: "object", properties: { id: { type: "string", description: "Its id." } }, required: ["id"] });
    const tool = (id: string, hook: string, input: any) => p.invoke({ kind: "tool", id, hook }, input);
    expect(await tool("delete-note", "confirm", { id: "a" })).toEqual({ message: "Delete it?", info: [{ name: "Note", value: "a" }], destructive: true });
    expect(p.logs.join()).not.toContain("deleting");
    expect(await tool("delete-note", "confirm", { id: "draft" })).toBeNull();
    expect(await tool("delete-note", "run", { id: "a" })).toEqual({ deleted: "a", loud: true });
    await expect(tool("delete-note", "run", { id: "gone" })).rejects.toThrow("No such note");
    expect(await tool("find", "run", {})).toEqual(["a", "b"]);

    expect(widgets.map((w: any) => [w.id, w.title, w.seconds])).toEqual([["next", "Next", 300], ["bare", "Bare", 60]]);
    const widget = (hook: string, ...args: any[]) => p.invoke({ kind: "widget", id: "next", hook }, ...args);
    const card = await widget("render");
    expect(card).toMatchObject({ value: "0", subtitle: "Notes", progress: 0.5, actions: [{ kind: "Plugin", title: "Add" }, { kind: "OpenInBrowser", target: "https://a.example/" }] });
    expect(await widget("onAction", card.actions[0].id)).toBeNull();
    expect((await widget("render")).value).toBe("1");
    expect(await p.invoke({ kind: "widget", id: "bare", hook: "render" })).toBeNull();

    expect(tasks).toMatchObject([{ id: "bar", triggers: [{ kind: "start" }, { kind: "preferences" }, { kind: "every", seconds: 600 }] }]);
    await p.invoke({ kind: "task", id: "bar", hook: "" });
    const [item] = p.called("MenuBar.Show").at(-1)!;
    expect(item).toMatchObject({ id: "bar", title: "N 0", tooltip: "Notes", rows: [{ title: "Idle" }, { type: "separator" }, { type: "header", title: "Do" }, { title: "Add", command: "raycast-menu" }] });
    await p.command(`${built.extension.config.id}.raycast-menu`, { context: item.rows[3].context });
    expect(p.called("MenuBar.Show").at(-1)![0].title).toBe("N 1");
  }, 30_000);
}

test("a menu-bar command stays out of the menu bar until its setting is on", async () => {
  const p = await start(await build(extension(PARTS, FILES), { way: "sandbox" }));
  await p.invoke({ kind: "task", id: "bar", hook: "" });
  expect(p.called("MenuBar.Show")).toEqual([]);
  expect(p.called("MenuBar.Hide")).toEqual([["bar"]]);
});

test("each widget template fits a card", async () => {
  const cards: [string, any][] = [
    [`<W.Status title="Up" subtitle="All is well" />`, { value: "Up", subtitle: "All is well" }],
    [`<W.List><W.List.Item title="A" subtitle={{ value: "x" }} accessories={[{ text: "9" }]} /><W.List.Item title="B" /><W.List.Item title="C" /><W.List.Item title="D" /></W.List>`, { lines: ["A · x · 9", "B", "C"] }],
    [`<W.Gauges variant={W.Gauges.Variant.Dial}><W.Gauges.Item title="CPU" fraction={0.256} /><W.Gauges.Item title="RAM" value="8 GB" /></W.Gauges>`, { lines: ["CPU: 26%", "RAM: 8 GB"] }],
    [`<W.Charts><W.Charts.Item title="Load" points={[1, null, { time: 1, value: 2.345 }]} /></W.Charts>`, { value: "2.35", subtitle: "Load" }],
    [`<W.Media media={{ title: "Song", artist: "Ann", duration: 100, position: 50, observedAt: 0, isPlaying: false }} onTogglePlayback={() => {}} />`, { value: "Song", subtitle: "Ann", progress: 0.5, actions: [{ id: "toggle-playback", title: "Play" }] }],
    [`<W.Timer title="Tea" endsAt={2000} pausedAt={1000} duration={4000} />`, { value: "Tea", subtitle: "Paused", progress: 0.75 }],
    [`<W.Timer title="Tea"><W.EmptyState title="No timer" subtitle="Start one" /></W.Timer>`, { value: "No timer", subtitle: "Start one" }],
  ];
  const widgets = cards.map((_, i) => ({ name: `w${i}`, title: `W${i}`, description: "A widget here." }));
  const files = Object.fromEntries(cards.map(([jsx], i) => [`src/widgets/w${i}.tsx`, `import { Widget as W } from "@raycast/api"; export default () => ${jsx.replace(/^<([\w.]+)/, "<$1 isLoading={false}")};`]));
  const p = await start(await build(extension({ commands: undefined, widgets }, files), { way: "sandbox" }));
  for (let i = 0; i < cards.length; i++) expect(await p.invoke({ kind: "widget", id: `w${i}`, hook: "render" })).toMatchObject(cards[i][1]);
});

test("a tool that can't be bundled is left out, and the rest works", async () => {
  const built = await build(extension(PARTS, { ...FILES, "src/tools/find.ts": `import x from "./nowhere"; export default x;` }));
  expect(built.extension.config.tools!.map((t) => t.name)).toEqual(["delete-note"]);
  expect(built.diagnostics.map((d) => d.message).join("\n")).toContain('The tool "Find" is left out');
});
