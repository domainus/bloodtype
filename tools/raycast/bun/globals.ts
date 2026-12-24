// Runs before anything else in an extension's process. Bun has the globals; this only makes the
// waits a render should know of count (`hold`), as runtime/globals.ts does in the sandbox.
import { promisify } from "node:util";
import { answered, linearKey } from "../runtime/exchanges";
import { hold } from "../runtime/host";

/** A longer timer is a poll or a clock, and a render doesn't wait for it. */
const SHORT_MS = 1500;
const set = setTimeout, clear = clearTimeout;
const here = import.meta.dir;

/** Holds until `work` settles, and hands it on. */
export function during<T>(work: Promise<T>): Promise<T> {
  const release = hold();
  work.then(release, release);
  return work;
}

const releases = new Map<any, () => void>();
function later(fn: (...args: any[]) => void, ms?: number, ...args: any[]): any {
  if ((ms || 0) > SHORT_MS || typeof fn !== "function") return set(fn, ms, ...args);
  const release = hold();
  const id = set(() => {
    releases.delete(id);
    try { fn(...args); } finally { release(); }
  }, ms);
  releases.set(id, release);
  return id;
}
Object.defineProperty(later, promisify.custom, { value: (ms: number, value: any) => new Promise((done) => later(() => done(value), ms)) });
function stop(id: any): void {
  clear(id);
  const release = releases.get(id);
  releases.delete(id);
  if (release) release();
}

const send = fetch;
/** A request as Bun sends it, but for what a sign-in changes about it. */
async function ask(input: any, init?: any): Promise<Response> {
  const url = String(input?.url ?? input), body = init?.body ?? (input instanceof Request && input.body ? await input.clone().text() : undefined);
  const here = answered(url, body instanceof URLSearchParams ? body.toString() : body);
  if (here) return new Response(here, { headers: { "content-type": "application/json" } });
  const headers = new Headers(init?.headers ?? input?.headers), given = headers.get("authorization");
  if (!given || linearKey(url, given) === given) return send(input, init);
  headers.set("authorization", linearKey(url, given));
  return send(input, { ...init, headers });
}

const BODIES = ["text", "json", "arrayBuffer", "blob", "bytes", "formData"];
function tracked(input: any, init?: any): Promise<Response> {
  return during(ask(input, init).then((answer: any) => {
    for (const name of BODIES) if (answer[name]) Object.defineProperty(answer, name, { configurable: true, value: () => during((Response.prototype as any)[name].call(answer)) });
    return answer;
  }));
}

Object.assign(globalThis, {
  __rcTimers: { set, clear }, __rcDir: here, __rcFile: here + "/main.mjs", __rcAssets: here + "/assets",
  setTimeout: later, clearTimeout: stop, fetch: Object.assign(tracked, { preconnect: send.preconnect }),
});
