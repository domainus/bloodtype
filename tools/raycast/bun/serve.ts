// An extension's process, outside the sandbox: runs the same runtime as the sandbox does, for the
// proxy at the other end of stdin and stdout (link.ts says what the lines hold).
import { mkdirSync } from "node:fs";
import { createInterface } from "node:readline";
import { format } from "node:util";
import * as host from "../runtime/host";
import { launch } from "../runtime/launcher";
import { countFrom } from "../runtime/screens";

/** With nothing asked for this long the process ends; the next hook starts another. */
const IDLE_MS = 5 * 60 * 1000;

const { set: later } = (globalThis as any).__rcTimers;
const plain = (v: any): any => (v === undefined ? null : JSON.parse(JSON.stringify(v) ?? "null"));

export function serve(config: host.Config, loaders: Record<string, () => any>): void {
  // stdout is the line to the proxy, so what the extension prints goes to the plugin's log.
  const print = process.stdout.write.bind(process.stdout);
  // The line break before it ends whatever a program of the extension's may have printed.
  const send = (message: any) => { print("\n" + JSON.stringify(message) + "\n"); };
  const info = (...args: any[]) => send({ info: format(...args) }), warn = (...args: any[]) => send({ warn: format(...args) });
  Object.assign(console, { log: info, info, debug: info, warn, error: warn, trace: warn });
  process.stdout.write = ((text: any) => { info(String(text).replace(/\n$/, "")); return true; }) as any;
  process.on("uncaughtException", (e: any) => warn("Uncaught: " + ((e && e.stack) || e)));
  process.on("unhandledRejection", (e: any) => warn("Unhandled rejection: " + ((e && e.stack) || e)));

  // ---- services: the synchronous ones answer from what the proxy sent along

  let store: Record<string, any> = {}, prefs: Record<string, any> = {}, env: any = {};
  let next = 1;
  const calls = new Map<number, { resolve: (v: any) => void; reject: (e: any) => void }>();
  const tell = (service: string, method: string, args: any[]) => send({ call: 0, service, method, args: args.map(plain) });
  const now: Record<string, (...args: any[]) => any> = {
    "Store.Get": (key: string) => (Object.hasOwn(store, key) ? plain(store[key]) : null),
    "Store.Set": (key: string, value: any) => { store[key] = plain(value); tell("Store", "Set", [key, value]); },
    "Store.Delete": (key: string) => { delete store[key]; tell("Store", "Delete", [key]); },
    "Store.Keys": () => Object.keys(store).sort(),
    "Preferences.Get": (id: string) => plain(prefs[id]),
    "Environment.Get": () => ({ ...env }),
    "Log.Info": info, "Log.Warn": warn,
    "Toast.Hide": (id: any) => tell("Toast", "Hide", [id]),
    "HUD.Show": (title: any) => tell("HUD", "Show", [title]),
  };
  const ask = (service: string, method: string, args: any[]) => new Promise((resolve, reject) => {
    const call = next++;
    calls.set(call, { resolve, reject });
    send({ call, service, method, args: args.map(plain) });
  });
  // Every row of a list may ask for the apps at once: those share one answer, each with its own copy.
  const asked = new Map<string, Promise<any>>();
  const actions = (args: any[]) => {
    const key = JSON.stringify(args);
    if (!asked.has(key)) asked.set(key, ask("BloodType", "Run", args).finally(() => asked.delete(key)));
    return (asked.get(key) as Promise<any>).then(plain);
  };
  const GetService = (service: string) => new Proxy({}, {
    get: (_, method) => now[`${service}.${String(method)}`] || ((...args: any[]) =>
      (service === "BloodType" && args[0] === "actions" ? actions(args) : ask(service, String(method), args))),
  });

  // ---- hooks

  const found: Record<string, any> = {};
  const add = (kind: string) => (spec: any) => { found[`${kind} ${spec.id}`] = spec; };
  const nothing = () => {};
  countFrom(Date.now());
  // Files and sockets answer a few turns of the event loop later, not within a promise chain.
  host.pace.turn = (quiet) => (quiet < 18 ? null : new Promise((done) => later(done, 2)));
  host.pace.loading = true;
  launch({ GetService, AddCommand: add("command"), AddView: add("view"), AddBackgroundTask: add("task"), AddTool: add("tool"), AddWidget: add("widget"), AddPreference: nothing }, config, loaders);

  let running = 0, last = Date.now();
  const hook = async (m: any) => {
    prefs = m.prefs;
    env = m.env;
    send({ got: m.hook });
    running++;
    try {
      const spec = found[`${m.target.kind} ${m.target.id}`];
      send({ done: m.hook, ok: true, value: await spec[m.target.hook || "run"](...m.args) });
    } catch (e: any) {
      if (e && e.stack) warn(e.stack);
      send({ done: m.hook, ok: false, value: host.describe(e) });
    }
    running--;
    last = Date.now();
  };
  const read = (m: any) => {
    if ("hook" in m) hook(m);
    else if ("answer" in m) {
      const call = calls.get(m.answer);
      calls.delete(m.answer);
      if (call) m.ok ? call.resolve(m.value ?? null) : call.reject(new Error(m.value));
    } else if (m.store) {
      ({ store, env } = m);
      try { if (env.supportPath) mkdirSync(env.supportPath, { recursive: true }); } catch { /* It says so itself when it writes there. */ }
    }
  };
  createInterface({ input: process.stdin }).on("line", (line) => read(JSON.parse(line)))
    // Blood Type closed the plugin, or is gone.
    .on("close", () => process.exit(0));
  setInterval(() => { if (!running && !host.pending() && Date.now() - last > IDLE_MS) process.exit(0); }, 30_000);
}
