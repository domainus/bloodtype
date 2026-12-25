// Runs a plugin's own init.js with stand-in services, to test how its parts work together.
import { mock } from "bun:test";

mock.module("@bloodtype/plugin", () => ({ defineLauncher: (setup: any) => setup }));

export function load(path: string, services: Record<string, any>, prefs: Record<string, unknown> = {}) {
  const store = new Map<string, any>();
  const had: Record<string, Map<string, any>> = { command: new Map(), view: new Map(), items: new Map(), task: new Map(), widget: new Map() };
  const defaults: Record<string, unknown> = {};
  const all: Record<string, any> = {
    Store: { Get: (k: string) => structuredClone(store.get(k) ?? null), Set: (k: string, v: any) => store.set(k, structuredClone(v)), Delete: (k: string) => store.delete(k) },
    Preferences: { Get: (k: string) => prefs[k] ?? defaults[k] ?? null, GetSecret: async (k: string) => prefs[k] },
    ...services,
  };
  const add = (kind: string) => (spec: any) => void had[kind].set(spec.id, spec);
  require(path)({
    id: path.split("/").at(-2),
    GetService: (name: string) => all[name] ?? {},
    AddCommand: add("command"), AddView: add("view"), AddItems: add("items"), AddBackgroundTask: add("task"), AddWidget: add("widget"), AddCalc() {},
    AddPreference: (p: any) => void (defaults[p.id] = p.default),
  });
  return { store, prefs, command: (id: string) => had.command.get(id), view: (id: string) => had.view.get(id), items: (id: string) => had.items.get(id), task: (id: string) => had.task.get(id), widget: (id: string) => had.widget.get(id) };
}
