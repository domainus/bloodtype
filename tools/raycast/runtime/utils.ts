// `@raycast/utils`: the hooks and helpers that make sense without Node or a DOM.
import { useCallback, useEffect, useMemo, useRef, useState } from "./react";
import { showToast, Toast } from "./feedback";
import { Icon } from "./icons";
import { Color } from "./images";
import { call, describe, service } from "./host";
import { fetch } from "./fetch";
import { LocalStorage } from "./storage";
import { execFile } from "./node/child_process";
import { AI } from "./ai";

export { createDeeplink, createExtensionDeeplink, createScriptCommandDeeplink, DeeplinkType } from "./deeplink";
export { getAccessToken, OAuthService, withAccessToken } from "./signin";
export { executeSQL, useSQL } from "./sql";
export { useStreamJSON } from "./stream-json";

const read = (key: string, initial: any): any => {
  const v = service("Store").Get(key);
  return v === null ? initial : v;
};

export function useCachedState(key: string, initial?: any, config?: { cacheNamespace?: string }): [any, (v: any) => void] {
  const at = "state:" + ((config && config.cacheNamespace) || "") + ":" + key;
  const [value, set] = useState(() => read(at, initial));
  const latest = useRef(value);
  latest.current = value;
  const save = useCallback((v: any) => {
    const next = typeof v === "function" ? v(latest.current) : v;
    latest.current = next;
    service("Store").Set(at, next);
    set(() => next);
  }, [at]);
  return [value, save];
}

/** Its values are JSON text in `LocalStorage`, as Raycast's are. */
export function useLocalStorage(key: string, initial?: any): any {
  const [state, set] = useState({ value: undefined, isLoading: true });
  useEffect(() => {
    LocalStorage.getItem(key).then((raw) => set({ value: raw === undefined ? initial : JSON.parse(raw), isLoading: false }));
  }, [key]);
  return {
    value: state.value, isLoading: state.isLoading,
    setValue: async (value: any) => { await LocalStorage.setItem(key, JSON.stringify(value)); set({ value, isLoading: false }); },
    removeValue: async () => { await LocalStorage.removeItem(key); set({ value: undefined, isLoading: false }); },
  };
}

// ---- promises

/** The core of every data hook: runs `fn(...args)` when `args` change, and keeps the last answer. */
export function usePromise(fn: (...args: any[]) => any, args?: any[], options?: any): any {
  const o = options || {};
  const given = args || [];
  const [state, set] = useState(() => ({ data: o.initialData, error: undefined, isLoading: o.execute !== false, hasMore: false, pageSize: undefined, paged: false }));
  // What callbacks need, kept out of state: the run that counts, the page it is on, the latest props.
  const now = useRef({ run: 0, page: 0, cursor: undefined, latest: undefined } as any).current;
  now.fn = fn;
  now.args = given;
  now.options = o;
  now.latest = state.data;

  const start = useCallback(async (page: number) => {
    const mine = ++now.run;
    const opts = now.options;
    if (opts.abortable) {
      if (opts.abortable.current) opts.abortable.current.abort();
      opts.abortable.current = new AbortController();
    }
    if (opts.onWillExecute) opts.onWillExecute(now.args);
    set((s: any) => Object.assign({}, s, { isLoading: true, error: undefined }));
    try {
      let answer = now.fn(...now.args);
      // Paged: `fn(...args)` returns the function that loads one page.
      const paged = typeof answer === "function";
      const last = page > 0 && Array.isArray(now.latest) ? now.latest[now.latest.length - 1] : undefined;
      if (paged) answer = answer({ page, lastItem: last, cursor: page > 0 ? now.cursor : undefined });
      const got = await answer;
      if (mine !== now.run) return undefined;
      const data = paged ? (page > 0 ? (now.latest || []).concat(got.data) : got.data) : got;
      now.page = page;
      if (paged) now.cursor = got.cursor;
      set({ data, error: undefined, isLoading: false, hasMore: paged && got.hasMore === true, pageSize: paged && got.data ? got.data.length : undefined, paged });
      if (opts.onData) opts.onData(data);
      if (opts.keep) opts.keep(data);
      return data;
    } catch (e: any) {
      if (mine !== now.run || (e && e.name === "AbortError")) return undefined;
      set((s: any) => Object.assign({}, s, { error: e, isLoading: false }));
      if (opts.onError) opts.onError(e);
      else showFailureToast(e, Object.assign({ title: "Failed to fetch latest data" }, opts.failureToastOptions));
      return undefined;
    }
  }, []);

  const key = JSON.stringify(given);
  const execute = o.execute !== false;
  useEffect(() => {
    if (!execute) {
      set((s: any) => (s.isLoading ? Object.assign({}, s, { isLoading: false }) : s));
      return;
    }
    if (!o.keepPreviousData && now.run > 0) set((s: any) => Object.assign({}, s, { data: o.initialData }));
    start(0);
  }, [key, execute]);

  const revalidate = useCallback(() => start(0), []);
  const mutate = useCallback(async (update?: Promise<any>, m?: any) => {
    const before = now.latest;
    const how = m || {};
    if (how.optimisticUpdate) set((s: any) => Object.assign({}, s, { data: how.optimisticUpdate(s.data) }));
    try {
      const result = update ? await update : undefined;
      if (how.shouldRevalidateAfter !== false) start(0);
      return result;
    } catch (e) {
      const undo = how.rollbackOnError;
      if (typeof undo === "function") set((s: any) => Object.assign({}, s, { data: undo(s.data) }));
      else if (undo !== false && how.optimisticUpdate) set((s: any) => Object.assign({}, s, { data: before }));
      throw e;
    }
  }, []);
  return {
    data: state.data, error: state.error, isLoading: state.isLoading, revalidate, mutate,
    pagination: state.paged ? { hasMore: state.hasMore, pageSize: state.pageSize || 20, onLoadMore: () => { start(now.page + 1); } } : undefined,
  };
}

/** Starts from the last answer for the same arguments, kept in the plugin's `Store`. */
export function useCachedPromise(fn: (...args: any[]) => any, args?: any[], options?: any): any {
  return cached("promise:" + String(fn), fn, args, options);
}
export function cached(name: string, fn: (...args: any[]) => any, args: any[] | undefined, options: any): any {
  const key = "cached:" + hash(name + JSON.stringify(args || []));
  const kept = useMemo(() => read(key, undefined), [key]);
  const out = usePromise(fn, args, Object.assign({}, options, { keep: (data: any) => service("Store").Set(key, data) }));
  return kept !== undefined && (out.data === undefined || out.data === (options && options.initialData)) ? Object.assign({}, out, { data: kept }) : out;
}
export function hash(text: string): string {
  let h = 5381;
  for (let i = 0; i < text.length; i++) h = ((h * 33) ^ text.charCodeAt(i)) >>> 0;
  return h.toString(36);
}

async function parse(response: any): Promise<any> {
  if (!response.ok) throw new Error(response.statusText || "HTTP " + response.status);
  const type = response.headers.get("content-type") || "";
  return /json/.test(type) ? response.json() : response.text();
}

export function useFetch(url: any, options?: any): any {
  const { parseResponse, mapResult, initialData, keepPreviousData, execute, onError, onData, onWillExecute, abortable, failureToastOptions, ...init } = options || {};
  const load = async (target: any) => {
    const parsed = await (parseResponse || parse)(await fetch(target, init));
    return mapResult ? mapResult(parsed) : { data: parsed };
  };
  const hook = { initialData, keepPreviousData, execute, onError, onData, onWillExecute, abortable, failureToastOptions };
  // A function of the page makes the hook load pages, and `mapResult` says whether more follow.
  if (typeof url === "function") return cached("fetch", (_: string) => (page: any) => load(url(page)), [String(url({ page: 0 })), init], hook);
  return cached("fetch", async (target: string) => (await load(target)).data, [String(url), init], hook);
}

export function useExec(file: string, args?: any, options?: any): any {
  const list = Array.isArray(args) ? args : [];
  const o = (Array.isArray(args) ? options : args) || {};
  return cached("exec", async (program: string, given: string[]) => {
    const whole = !Array.isArray(args) || o.shell;
    const ran: any = await new Promise((resolve, reject) => {
      const done = (e: any, stdout: string, stderr: string) => (e && !o.parseOutput ? reject(e) : resolve({ stdout, stderr, error: e || undefined, exitCode: e ? e.code : 0 }));
      if (whole) execFile("/bin/sh", ["-c", [program].concat(given).join(" ")], o, done);
      else execFile(program, given, o, done);
    });
    if (o.parseOutput) return o.parseOutput(Object.assign({ command: file, options: o }, ran));
    return o.stripFinalNewline === false ? ran.stdout : ran.stdout.replace(/\r?\n$/, "");
  }, [file, list], o);
}

/** Quick AI's answer to `prompt`: it comes in one piece, whatever `stream` says. */
export function useAI(prompt: string, options?: any): any {
  const { creativity, model, stream, ...rest } = options || {};
  const state = usePromise(async (text: string) => AI.ask(text, { creativity, model }), [prompt], rest);
  return Object.assign({}, state, { data: state.data === undefined ? "" : state.data });
}

/** `fn` with its answers kept in the plugin's `Store`, for `maxAge` milliseconds when that is given. */
export function withCache(fn: (...args: any[]) => Promise<any>, options?: any): any {
  const { validate, maxAge } = options || {}, prefix = "withCache:" + hash(String(fn)) + ":";
  const run = async (...args: any[]) => {
    const key = prefix + hash(JSON.stringify(args)), kept = service("Store").Get(key);
    if (kept && (maxAge === undefined || Date.now() - kept.at < maxAge) && (!validate || validate(kept.data))) return kept.data;
    const data = await fn(...args);
    service("Store").Set(key, { at: Date.now(), data });
    return data;
  };
  return Object.assign(run, { clearCache: () => { for (const k of service("Store").Keys()) if (k.startsWith(prefix)) service("Store").Delete(k); } });
}

// ---- forms

export const FormValidation = { Required: "required" };

function check(rule: any, value: any): string | undefined {
  if (rule === FormValidation.Required) return value === undefined || value === null || value === "" || (Array.isArray(value) && !value.length) ? "The item is required" : undefined;
  return (typeof rule === "function" && rule(value)) || undefined;
}

export function useForm(props: any): any {
  const { onSubmit, initialValues, validation } = props;
  const [values, setValues] = useState(() => Object.assign({}, initialValues));
  const [errors, setErrors] = useState({});
  const rules = validation || {};
  const setValue = (id: string, value: any) => setValues((all: any) => Object.assign({}, all, { [id]: typeof value === "function" ? value(all[id]) : value }));
  const setValidationError = (id: string, error: any) => setErrors((all: any) => (all[id] === (error || undefined) ? all : Object.assign({}, all, { [id]: error || undefined })));
  const item = (id: string) => ({
    id, value: values[id], error: (errors as any)[id],
    onChange: (value: any) => {
      if ((errors as any)[id]) setValidationError(id, check(rules[id], value));
      setValue(id, value);
    },
    onBlur: (event: any) => setValidationError(id, check(rules[id], event && event.target ? event.target.value : values[id])),
  });
  const itemProps: any = {};
  for (const id of Object.keys(Object.assign({}, initialValues, validation, values))) itemProps[id] = item(id);
  return {
    values, itemProps, setValue, setValidationError, focus: () => {},
    reset: (next?: any) => { setErrors({}); setValues(Object.assign({}, initialValues, next)); },
    handleSubmit: async (submitted: any) => {
      const found: any = {};
      for (const id of Object.keys(rules)) {
        const error = check(rules[id], submitted[id]);
        if (error) found[id] = error;
      }
      setErrors(found);
      return Object.keys(found).length ? false : onSubmit(submitted);
    },
  };
}

// ---- helpers

export async function showFailureToast(error: any, options?: any): Promise<any> {
  const o = options || {};
  return showToast({ style: Toast.Style.Failure, title: o.title || "Something went wrong", message: o.message || describe(error), primaryAction: o.primaryAction });
}
export async function showSuccessToast(title: string, message?: string): Promise<any> { return showToast({ style: Toast.Style.Success, title, message }); }

export function getFavicon(url: any, options?: any): any {
  const host = new URL(String(url && url.href ? url.href : url)).hostname;
  const o = options || {};
  return { source: `https://www.google.com/s2/favicons?sz=${o.size || 64}&domain=${host}`, fallback: o.fallback || Icon.Link, mask: o.mask };
}
export function getAvatarIcon(name: string): any { return { source: Icon.PersonCircle, tintColor: Object.values(Color)[String(name).length % 7] }; }
export function getProgressIcon(progress: number, color?: any): any { return { source: progress >= 1 ? Icon.CircleProgress100 : progress > 0 ? Icon.CircleProgress50 : Icon.Circle, tintColor: color || Color.Red }; }

export async function runAppleScript(script: string, args?: any): Promise<string> {
  const list = Array.isArray(args) ? args : [];
  const ran = await call("Process", "Run", "osascript", ["-e", script].concat(list));
  if (ran.status !== 0) throw new Error(ran.stderr || "osascript failed");
  return ran.stdout.replace(/\n$/, "");
}

export async function runPowerShellScript(): Promise<string> { throw new Error("PowerShell scripts run only on Windows"); }

/** A visit counts half after ten days, so what is used now comes before what was used a lot. */
const HALF_MS = 10 * 24 * 60 * 60 * 1000;

/** Sorts by how often and how lately an item was visited. */
export function useFrecencySorting(data?: any[], options?: any): any {
  const { key, namespace, sortUnvisited } = options || {};
  const keyOf = key || ((i: any) => i.id);
  const [visits, save] = useCachedState("visits", {}, { cacheNamespace: "frecency:" + (namespace || "") });
  const now = Date.now();
  const score = (v: any) => (v ? v.score * Math.pow(0.5, (now - v.at) / HALF_MS) : 0);
  const of = (i: any) => score(visits[keyOf(i)]);
  return {
    data: (data || []).slice().sort((a, b) => {
      const [x, y] = [of(a), of(b)];
      return x || y || !sortUnvisited ? y - x : sortUnvisited(a, b);
    }),
    visitItem: async (i: any) => save((all: any) => Object.assign({}, all, { [keyOf(i)]: { score: score(all[keyOf(i)]) + 1, at: Date.now() } })),
    resetRanking: async (i: any) => save((all: any) => Object.assign({}, all, { [keyOf(i)]: undefined })),
  };
}
