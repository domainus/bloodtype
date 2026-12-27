// Runs a built plugin under Blood Type's own runtime.js, as the app does, but in Bun's engine.
// libs/plugins/raycast_generated_tests.blood runs the fixture in Psychoscript itself.
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { build, write, type Built, type Way } from "../src/build";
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
      if (value instanceof Promise) { value.then((v) => this.host.settle(c.id, true, v), (e) => this.host.settle(c.id, false, e.message)); continue; }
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

export function start(built: Built, world: World = {}): Promise<Running> {
  return run(built.extension.config.id, built.permissions, { "init.js": built.code }, world);
}

/** Blood Type's side of `Process.Open` and its kin, over real programs. */
export class Programs {
  open = new Map<string, { child: any; lines: string[]; ended: boolean; wake: () => void }>();
  /** The programs' stderr. */
  said = "";
  answer(method: string, args: any[]): any {
    const at = this.open.get(args[0]);
    switch (method) {
      case "Process.Open": {
        const child = Bun.spawn([args[0] === "bun" ? process.execPath : args[0], ...args[1]], { cwd: args[2]?.cwd, stdin: "pipe", stdout: "pipe", stderr: "pipe" });
        const program = { child, lines: [] as string[], ended: false, wake: () => {} };
        (async () => {
          let rest = "";
          const text = new TextDecoder();
          for await (const chunk of child.stdout) {
            const lines = (rest + text.decode(chunk, { stream: true })).split("\n");
            rest = lines.pop()!;
            program.lines.push(...lines);
            program.wake();
          }
          program.ended = true;
          program.wake();
        })();
        new Response(child.stderr).text().then((t) => { this.said += t; });
        this.open.set(String(child.pid), program);
        return String(child.pid);
      }
      case "Process.Write": if (at!.ended) return new Error("it has ended"); at!.child.stdin.write(args[1] + "\n"); at!.child.stdin.flush(); return null;
      case "Process.Read": return (async () => {
        if (!at!.lines.length && !at!.ended) await new Promise<void>((done) => { at!.wake = done; });
        return at!.lines.length ? at!.lines.splice(0) : null;
      })();
    }
    return undefined;
  }
  close(): void { for (const p of this.open.values()) p.child.stdin.end(); }
}

/** A plugin built for Bun, written to a folder and running with its process. */
export async function startBun(built: Built, world: World = {}, programs = new Programs()): Promise<Running> {
  const dir = join(mkdtempSync(join(tmpdir(), "raycast-bun-")), built.extension.config.id);
  write(built, dir);
  return startWritten(dir, world, programs);
}
export function startWritten(dir: string, world: World = {}, programs = new Programs()): Promise<Running> {
  const answer: Answer = (method, args) => (/^Process\.(Open|Write|Read|Close)$/.test(method) ? programs.answer(method, args) : world.answer ? world.answer(method, args) : null);
  return startFolder(dir, { ...world, answer, environment: { platform: process.platform === "darwin" ? "macos" : "linux", pluginPath: dir, supportPath: join(dirname(dir), "support"), ...world.environment } });
}

/** One of Blood Type's own plugins, from its folder. */
export function startFolder(dir: string, world: World = {}): Promise<Running> {
  const manifest = Bun.TOML.parse(readFileSync(join(dir, "plugin.toml"), "utf8")) as any;
  const scripts = (folder: string, prefix = "") => (existsSync(folder) ? readdirSync(folder) : []).filter((f) => f.endsWith(".js")).map((f) => [prefix + f, readFileSync(join(folder, f), "utf8")]);
  return run(manifest.id, manifest.permissions || [], Object.fromEntries([...scripts(dir), ...scripts(join(dir, "../shared"), "../shared/")]), world);
}

async function run(id: string, permissions: string[], modules: Record<string, string>, world: World): Promise<Running> {
  const code = Object.keys(modules).map((name) => `$bloodtype.modules[${JSON.stringify(name)}] = function (module, exports, require) {${modules[name]}\n};`).join("\n");
  const host = new Function(`${RUNTIME}\n${code}\nreturn $bloodtype.host;`)();
  const methods = contract.services.flatMap((s: any) => s.methods.map((m: any) => ({ service: s.name, name: m.name, need: needOf(s, m) })));
  const running = new Running(host, world);
  host.start({
    id, contract: CONTRACT, entry: "init.js", permissions, methods, defaults: {},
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
export async function sample(source: string, world: World = {}, options: { mode?: string; command?: any; files?: Record<string, string>; manifest?: any; permissions?: string[]; way?: Way } = {}): Promise<Running> {
  const dir = extension({ commands: [{ name: "main", title: "Main", mode: options.mode || "view", ...options.command }], ...options.manifest }, { "src/main.tsx": source, ...options.files });
  const built = await build(dir, { permissions: options.permissions, way: options.way || "sandbox" });
  return built.way === "bun" ? startBun(built, world) : start(built, world);
}
