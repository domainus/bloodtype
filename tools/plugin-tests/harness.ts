// Runs a plugin's own `init.js` against stand-in services: programs really run, everything else is
// kept in `log`. For checks of a whole feature; pure modules are tested on their own.
import { mock } from "bun:test";
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";

mock.module("@bloodtype/plugin", () => ({ default: { defineLauncher: (f: any) => f }, defineLauncher: (f: any) => f }));

export type Host = {
    views: Record<string, any>; commands: Record<string, any>; tasks: Record<string, any>; fallbacks: Record<string, any>; items: Record<string, any>;
    store: Record<string, any>; prefs: Record<string, any>; log: any[][]; confirm: boolean; env: Record<string, string>;
};

export function load(id: string, given: Partial<Host> & { platform?: string; home?: string; services?: Record<string, any> } = {}): Host {
    const root = resolve(import.meta.dir, "../../plugins", id);
    const h: Host = { views: {}, commands: {}, tasks: {}, fallbacks: {}, items: {}, store: given.store ?? {}, prefs: given.prefs ?? {}, log: [], confirm: given.confirm ?? true, env: given.env ?? {} };
    const note = (name: string, value?: any) => (...args: any[]) => { h.log.push([name, ...args]); return Promise.resolve(value); };
    const defaults: Record<string, any> = {};
    const support = `${given.home}/data/plugins/${id}/support`;
    if (given.home) mkdirSync(support, { recursive: true });
    const services: Record<string, any> = {
        Store: { Get: (k: string) => structuredClone(h.store[k]), Set: (k: string, v: any) => { h.store[k] = structuredClone(v); }, Delete: (k: string) => { delete h.store[k]; }, Keys: () => Object.keys(h.store) },
        Preferences: { Get: (k: string) => h.prefs[k] ?? defaults[k] },
        Environment: { Get: () => ({ platform: given.platform ?? (process.platform === "darwin" ? "macos" : "linux"), supportPath: support, pluginsPath: `${given.home}/config/plugins`, pluginPath: root, bloodtypeVersion: "0.0.1" }) },
        Process: {
            async Run(program: string, args: string[] = [], o: any = {}) {
                h.log.push(["Process.Run", program, ...args]);
                const p = Bun.spawn([program, ...args], { stdin: o.stdin === undefined ? "ignore" : new Blob([o.stdin]), stdout: "pipe", stderr: "pipe", cwd: o.cwd, env: { ...process.env, ...h.env, ...o.env } });
                const [stdout, stderr, status] = await Promise.all([new Response(p.stdout).text(), new Response(p.stderr).text(), p.exited]);
                return { status, stdout, stderr };
            },
        },
        Alert: { Confirm: (a: any) => { h.log.push(["Alert.Confirm", a]); return Promise.resolve(h.confirm); } },
        ...given.services,
    };
    const ctx: any = {
        id,
        GetService: (name: string) => services[name] ?? new Proxy({}, { get: (_t, m) => note(`${name}.${String(m)}`) }),
        AddView: (v: any) => { h.views[v.id] = v; }, AddCommand: (c: any) => { h.commands[c.id] = c; }, AddItems: (i: any) => { h.items[i.id] = i; },
        AddBackgroundTask: (t: any) => { h.tasks[t.id] = t; }, AddPreference: (p: any) => { defaults[p.id] = p.default; },
        AddFallback: (f: any) => { h.fallbacks[f.id] = f; }, AddTextTrigger() {}, RemoveTextTrigger() {}, AddCalc() {}, AddWidget() {},
    };
    require(`${root}/init.js`)(ctx);
    return h;
}

/** Every call of one service method. */
export const calls = (h: Host, name: string) => h.log.filter((l) => l[0] === name).map((l) => l.slice(1));
