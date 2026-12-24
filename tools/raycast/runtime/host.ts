// The bridge to Blood Type: its services, what a running hook has asked for, and the count of
// calls still out, which tells `settle` (root.ts) when a render has nothing left to wait for.

import type { SignIn } from "./providers";

type Service = Record<string, (...args: any[]) => any>;

export interface Pref { name: string; id: string; type: string; title: string; required: boolean; default: any; data: { title: string; value: string }[] }
export interface CommandConfig {
  name: string; title: string; subtitle?: string; mode: "view" | "no-view" | "menu-bar"; keywords: string[]; icon?: any;
  arguments: any[]; preferences: Pref[]; interval?: string;
}
/** An AI tool. `asks`: it may have a `confirmation`. */
export interface ToolConfig { name: string; title: string; description: string; input?: any; instructions?: string; asks: boolean; preferences: Pref[] }
export interface WidgetConfig { name: string; title: string; description: string; icon?: any; interval?: string; preferences: Pref[] }
export interface Config {
  id: string; name: string; title: string; owner: string; version: string;
  preferences: Pref[]; commands: CommandConfig[]; tools?: ToolConfig[]; widgets?: WidgetConfig[]; assets: string[];
  /** The services it signs in to (src/signin.ts). */
  signIns?: SignIn[];
}

let context: any = null;
export let config: Config = { id: "", name: "", title: "", owner: "", version: "", preferences: [], commands: [], assets: [] };

export function attach(ctx: any, given: Config): void {
  context = ctx;
  config = given;
}

export function service(name: string): Service { return context.GetService(name); }

// ---- waiting

/**
 * How a render tells that nothing more is coming. In the sandbox every wait is a call counted here.
 * Outside of it (bun/serve.ts) code also waits for files and sockets: `turn` then gives those time,
 * and `loading` has a view's own `isLoading` count too.
 */
export const pace: { turn: (quiet: number) => any; loading: boolean } = { turn: () => null, loading: false };

let out = 0; // calls and short timers a render waits for
let asking = 0; // questions the user is reading: no deadline runs meanwhile
let listeners: (() => void)[] = [];

export function changed(): void {
  const now = listeners;
  listeners = [];
  for (const wake of now) wake();
}
export function nextChange(): Promise<void> { return new Promise((resolve) => { listeners.push(resolve); }); }
export function pending(): number { return out; }
export function isAsking(): boolean { return asking > 0; }

export function hold(): () => void {
  let held = true;
  out++;
  return () => {
    if (!held) return;
    held = false;
    out--;
    changed();
  };
}

/** Calls a service method and has renders wait for its answer. */
export async function call(name: string, method: string, ...args: any[]): Promise<any> {
  const release = hold();
  try { return await service(name)[method](...args); } finally { release(); }
}

/** The same for a call the user answers, however long that takes. */
export async function ask(name: string, method: string, ...args: any[]): Promise<any> {
  asking++;
  try { return await call(name, method, ...args); } finally { asking--; changed(); }
}

export function warn(message: string): void { service("Log").Warn(message); }
const warned = new Set<string>();
/** A warning about how a view is written, which every render would repeat. */
export function warnOnce(message: string): void {
  if (warned.has(message)) return;
  warned.add(message);
  warn(message);
}
export function describe(e: any): string { return e && e.message ? String(e.message) : String(e); }

// ---- what runs now

export interface Nav { push?: string; props?: any; pop?: boolean; popToRoot?: boolean; close?: boolean; reload?: boolean; clearSearchBar?: boolean }

/** One run of an action, a form's submit or a no-view command. */
export interface Session { nav: Nav | null; done: boolean; toast: string | null }

let sessions: Session[] = [];
export let command: CommandConfig | null = null;
export let launchType = "userInitiated";
/** The launcher was closed by the code running now: a toast wouldn't be seen. */
export let closed = false;

/** `name` is a command's, or `tools/<name>` or `widgets/<name>`. */
export function enter(name: string, type?: string): void {
  const [folder, short] = name.split("/");
  const other = short === undefined ? undefined : ((folder === "tools" ? config.tools : config.widgets) || []).find((c) => c.name === short);
  command = config.commands.find((c) => c.name === name) || (other ? { arguments: [], keywords: [], mode: "no-view", ...other } : command);
  launchType = type || "userInitiated";
  closed = false;
}
export function close(): void { closed = true; }

export function begin(): Session {
  const session: Session = { nav: null, done: false, toast: null };
  sessions.push(session);
  return session;
}
export function end(session: Session): void {
  session.done = true;
  sessions = sessions.filter((s) => s !== session);
}
/** The latest run still going; none once its answer went back. */
export function session(): Session | null { return sessions.length ? sessions[sessions.length - 1] : null; }

/** Asks the launcher to go somewhere, which it does when the hook running now answers. */
export function navigate(nav: Nav): void {
  const s = session();
  if (!s) {
    warn("push, pop, popToRoot and closeMainWindow work only while an action, a form's submit or a no-view command runs (10 seconds at most).");
    return;
  }
  s.nav = Object.assign({}, s.nav, nav);
  changed();
}

// ---- preferences

let secrets: Record<string, string | undefined> = {};

function active(): Pref[] { return config.preferences.concat(command ? command.preferences : []); }

/** Secrets only come asynchronously; a command's code reads its preferences synchronously. */
export async function loadSecrets(): Promise<void> {
  for (const p of active()) {
    if (p.type === "password") secrets[p.id] = (await call("Preferences", "GetSecret", p.id)) || undefined;
  }
}

function read(p: Pref): any {
  if (p.type === "password") return secrets[p.id] === undefined ? p.default : secrets[p.id];
  const value = service("Preferences").Get(p.id);
  if (value === null || value === undefined) return p.type === "checkbox" ? p.default === true : p.default;
  if (p.type === "dropdown") {
    // Blood Type lists a dropdown's titles, and answers with the one picked.
    const picked = p.data.find((d) => d.title === value) || p.data.find((d) => d.value === value);
    return picked ? picked.value : value;
  }
  return value;
}

export function preferences(): Record<string, any> {
  const values: Record<string, any> = {};
  for (const p of active()) values[p.name] = read(p);
  return values;
}

/** The titles of required preferences still empty: Raycast asks for them before a command runs. */
export function missing(): string[] {
  const values = preferences();
  return active().filter((p) => p.required && p.type !== "checkbox" && !values[p.name]).map((p) => p.title);
}
