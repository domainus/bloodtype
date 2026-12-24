// `useStreamJSON` of `@raycast/utils`: the whole file is read, and then shown page by page.
// Node's own under Bun, the sandbox's stand-in elsewhere.
import { readFile } from "fs/promises";
import { fetch } from "./fetch";
import { cached } from "./utils";

/** The array at `path` ("a.b"), or at the first path the pattern matches. */
function find(value: any, path: any): any[] | undefined {
  const matches = (at: string) => (path === undefined ? at === "" : typeof path === "string" ? at === path : path.test(at));
  const queue: { at: string; value: any }[] = [{ at: "", value }];
  for (let i = 0; i < queue.length; i++) {
    const { at, value: v } = queue[i];
    if (Array.isArray(v) && matches(at)) return v;
    if (v !== null && typeof v === "object" && !Array.isArray(v)) for (const k of Object.keys(v)) queue.push({ at: at ? at + "." + k : k, value: v[k] });
  }
  return undefined;
}

/** The last file read, so that its next page doesn't read it again. */
let last: { key: string; items: any[] } | null = null;

async function items(url: string, path: any, init: any): Promise<any[]> {
  let text: string;
  if (/^https?:/.test(url)) {
    const r = await fetch(url, init);
    if (!r.ok) throw new Error(r.statusText || "HTTP " + r.status);
    text = await r.text();
  } else text = String(await readFile(decodeURIComponent(url.replace(/^file:\/\//, "")), "utf8"));
  const value = JSON.parse(text), found = find(value, path);
  if (found) return found;
  if (path === undefined) return [value]; // One object is a list of one.
  throw new Error(`There is no list at ${path} in ${url}`);
}

export function useStreamJSON(url: any, options?: any): any {
  const { filter, transform, dataPath, pageSize, initialData, keepPreviousData, execute, onError, onData, onWillExecute, failureToastOptions, ...init } = options || {};
  const size = pageSize || 20, address = String(url && url.href ? url.href : url);
  const load = (target: string) => async ({ page }: any) => {
    const key = target + "\n" + String(dataPath);
    if (page === 0 || !last || last.key !== key) {
      let all = await items(target, dataPath, init);
      if (transform) all = all.map(transform);
      if (filter) all = all.filter(filter);
      last = { key, items: all };
    }
    return { data: last.items.slice(page * size, (page + 1) * size), hasMore: last.items.length > (page + 1) * size };
  };
  return cached("stream", load, [address], { initialData, keepPreviousData, execute, onError, onData, onWillExecute, failureToastOptions });
}
