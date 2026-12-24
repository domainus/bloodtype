// The globals Raycast code expects and Psychoscript doesn't have. build.ts declares these names at
// the top of the bundle, and sends every free `setTimeout` and `globalThis` here with `define`.
import { hold } from "./host";
import { fetch as fetchShim, Headers as HeadersShim, Response as ResponseShim } from "./fetch";
import { process as processShim } from "./node/process";

declare let fetch: any, Response: any, process: any, AbortController: any, queueMicrotask: any, performance: any, setImmediate: any;
declare let __rcGlobal: any, __rcSetTimeout: any, __rcClearTimeout: any;
declare const __rcTimers: any;

/** A longer timer is a poll or a clock, and a render doesn't wait for it. */
const SHORT_MS = 1500;

const releases = new Map<any, () => void>();

__rcSetTimeout = function (fn: (...args: any[]) => void, ms?: number, ...args: any[]) {
  const release = (ms || 0) <= SHORT_MS ? hold() : null;
  const id = __rcTimers.set(() => {
    releases.delete(id);
    try { fn(...args); } finally { if (release) release(); }
  }, ms);
  if (release) releases.set(id, release);
  return id;
};
__rcClearTimeout = function (id: any) {
  __rcTimers.clear(id);
  const release = releases.get(id);
  releases.delete(id);
  if (release) release();
};

fetch = fetchShim;
Response = ResponseShim;
process = processShim;
queueMicrotask = (fn: () => void) => { Promise.resolve().then(fn); };
setImmediate = (fn: (...args: any[]) => void, ...args: any[]) => __rcSetTimeout(fn, 0, ...args);
performance = { now: () => Date.now() };

class Signal {
  aborted = false;
  reason: any = undefined;
  onabort: any = null;
  handlers: any[] = [];
  addEventListener(_: string, fn: any) { this.handlers.push(fn); }
  removeEventListener(_: string, fn: any) { this.handlers = this.handlers.filter((h) => h !== fn); }
  throwIfAborted() { if (this.aborted) throw this.reason; }
}
class Controller {
  signal = new Signal();
  abort(reason?: any) {
    const s = this.signal;
    if (s.aborted) return;
    s.aborted = true;
    s.reason = reason;
    if (!reason) {
      s.reason = new Error("This operation was aborted");
      s.reason.name = "AbortError";
    }
    if (s.onabort) s.onabort();
    for (const fn of s.handlers) fn();
  }
}
AbortController = Controller;

Object.assign(__rcGlobal, {
  fetch, Headers: HeadersShim, Response, process, AbortController, queueMicrotask, performance, setImmediate, setTimeout: __rcSetTimeout, clearTimeout: __rcClearTimeout,
  setInterval, clearInterval, console, crypto, Buffer, URL, URLSearchParams, TextEncoder, TextDecoder, Date, Math, JSON, Object, Array, Promise,
  // Lodash takes these from the global object.
  Function, String, Number, Boolean, RegExp, Symbol, Map, Set, WeakMap, Error, TypeError, RangeError, SyntaxError,
  ArrayBuffer, DataView, Uint8Array, parseInt, parseFloat, isNaN, isFinite, encodeURIComponent, decodeURIComponent,
});

// Psychoscript refuses this on a string, where JavaScript gives its characters. Packages split text with it.
const slice = Array.prototype.slice;
Array.prototype.slice = function (this: any, from?: number, to?: number): any[] {
  return slice.call(typeof this === "string" ? Array.from(this as string) : this, from, to);
};
