// Runs a built plugin under Blood Type's own runtime.js, as the app does, but in Bun's engine.
// libs/plugins/raycast_generated_tests.blood runs the fixture in Psychoscript itself.
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { build, type Built } from "../src/build";
import { CONTRACT, REPO } from "../src/contract";

const RUNTIME = readFileSync(join(REPO, "resources/runtime.js"), "utf8");
const contract = JSON.parse(readFileSync(join(REPO, "contract/contract.json"), "utf8"));

export const FIXTURE = join(REPO, "tools/raycast/fixtures/hello-raycast");

/** Answers a service call: a value, or an Error to reject with. `undefined` leaves it waiting. */
export type Answer = (method: string, args: any[]) => any;

export interface World { store?: any; prefs?: any; environment?: any; answer?: Answer }

export class Running {
  host: any;
  answer: Answer;
  contributions: any = null;
  store: any;
  calls: { method: string; args: any[] }[] = [];
  logs: string[] = [];
  results = new Map<number, any>();
  next = 1;
  constructor(host: any, world: World) {
    this.host = host;
    this.store = world.store || {};
    this.answer = world.answer || (() => null);
  }

  async take(): Promise<void> {
    await new Promise((r) => setImmediate(r));
    const step = this.host.take();
    if (step.contributions) this.contributions = step.contributions;
    if (step.store) this.store = step.store;
    for (const l of step.logs) this.logs.push(l.text);
    for (const r of step.results) this.results.set(r.id, r);
    for (const c of step.calls) {
      this.calls.push({ method: c.method, args: c.args });
      if (c.id === 0) continue;
      const value = this.answer(c.method, c.args);
      if (value === undefined) continue;
      if (value instanceof Error) this.host.settle(c.id, false, value.message);
      else this.host.settle(c.id, true, value);
      await this.take();
    }
  }

  async invoke(target: any, ...args: any[]): Promise<any> {
    const id = this.next++;
    this.host.invoke(id, target, args);
    const end = Date.now() + 15000;
    for (;;) {
      await this.take();
      const done = this.results.get(id);
      if (done) {
        if (!done.ok) throw new Error(done.error);
        return done.value;
      }
      if (Date.now() > end) throw new Error("the plugin never answered");
      await new Promise((r) => setTimeout(r, 2));
      this.host.tick();
    }
  }
  /** `id` is the full one, `plugin.command`. */
  command(id: string, props: any = {}): Promise<any> { return this.invoke({ kind: "command", id }, { arguments: {}, launchType: "launcher", ...props }); }
  hook(view: string, hook: string, ...args: any[]): Promise<any> { return this.invoke({ kind: "view", id: view, hook }, ...args); }
  render(view: string, props: any = null, query = "", filter: string | null = null): Promise<any> { return this.hook(view, "render", props, query, filter); }
  called(method: string): any[][] { return this.calls.filter((c) => c.method === method).map((c) => c.args); }
}

export async function start(built: Built, world: World = {}): Promise<Running> {
  const host = new Function(`${RUNTIME}\n$bloodtype.modules["init.js"] = function (module, exports, require) {${built.code}\n};\nreturn $bloodtype.host;`)();
  const methods = contract.services.flatMap((s: any) => s.methods.map((m: any) => ({ service: s.name, name: m.name, need: needOf(s, m) })));
  const running = new Running(host, world);
  host.start({
    id: built.extension.config.id, contract: CONTRACT, entry: "init.js", permissions: built.permissions, methods, defaults: {},
    store: world.store || {}, prefs: world.prefs || {}, environment: { appearance: "dark", platform: "macos", supportPath: "/Users/demo/Library/x", ...world.environment },
  });
  await running.take();
  return running;
}
function needOf(service: any, method: any): string | null {
  const need = method.permission === undefined ? service.permission : method.permission;
  return need === "net" ? "net:<host>" : need || null;
}

/** Writes an extension from its files into a new folder. */
export function extension(manifest: any, files: Record<string, string>): string {
  const dir = mkdtempSync(join(tmpdir(), "raycast-extension-"));
  const write = (path: string, text: string) => { mkdirSync(dirname(join(dir, path)), { recursive: true }); writeFileSync(join(dir, path), text); };
  write("package.json", typeof manifest === "string" ? manifest : JSON.stringify({ name: "sample", title: "Sample", ...manifest }));
  for (const path of Object.keys(files)) write(path, files[path]);
  return dir;
}
/** An extension of one command, running. */
export async function sample(source: string, world: World = {}, options: { mode?: string; command?: any; files?: Record<string, string>; manifest?: any; permissions?: string[] } = {}): Promise<Running> {
  const dir = extension({ commands: [{ name: "main", title: "Main", mode: options.mode || "view", ...options.command }], ...options.manifest }, { "src/main.tsx": source, ...options.files });
  return start(await build(dir, { permissions: options.permissions }), world);
}
