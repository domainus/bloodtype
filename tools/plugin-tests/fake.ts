// Runs a plugin's init.js against made-up services, to test what it asks of them.
import { mock } from "bun:test";

mock.module("@bloodtype/plugin", () => ({ defineLauncher: (f: unknown) => f, default: { defineLauncher: (f: unknown) => f } }));

type Services = Record<string, Record<string, unknown>>;

export function load(id: string, services: Services, prefs: Record<string, unknown> = {}) {
    const added: Record<string, any> = {};
    const add = (spec: any) => void (added[spec.id] = spec);
    const store = new Map<string, unknown>();
    const all: Services = {
        Store: { Get: (k: string) => structuredClone(store.get(k)), Set: (k: string, v: unknown) => void store.set(k, structuredClone(v)) },
        Preferences: { Get: (k: string) => prefs[k] },
        Environment: { Get: () => ({ platform: "macos" }) },
        Toast: { Show: () => {} },
        ...services,
    };
    const ctx = { GetService: (n: string) => all[n] ?? {}, AddCommand: add, AddWidget: add, AddView: add, AddBackgroundTask: add, AddPreference: () => {} };
    require(`../../plugins/${id}/init.js`)(ctx);
    return { added, store };
}
