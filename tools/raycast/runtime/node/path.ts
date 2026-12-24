// `node:path`, POSIX only.
export const sep = "/";
export const delimiter = ":";

export function normalize(path: string): string {
  if (!path) return ".";
  const absolute = path.startsWith("/"), slash = path.endsWith("/");
  const out: string[] = [];
  for (const part of path.split("/")) {
    if (part === "" || part === ".") continue;
    if (part !== "..") out.push(part);
    else if (out.length && out[out.length - 1] !== "..") out.pop();
    else if (!absolute) out.push(part);
  }
  const body = out.join("/");
  if (!body) return absolute ? "/" : slash ? "./" : ".";
  return (absolute ? "/" : "") + body + (slash ? "/" : "");
}
export function join(...parts: string[]): string { return normalize(parts.filter((p) => p !== "").join("/")); }
/** A plugin has no working directory: paths resolve from `/`. */
export function resolve(...parts: string[]): string {
  let path = "";
  for (const part of parts) if (part) path = part.startsWith("/") ? part : path + "/" + part;
  const out = normalize(path.startsWith("/") ? path : "/" + path);
  return out.length > 1 ? out.replace(/\/$/, "") : out;
}
export function isAbsolute(path: string): boolean { return path.startsWith("/"); }
export function dirname(path: string): string {
  const cut = path.replace(/\/+$/, "").lastIndexOf("/");
  if (cut < 0) return path.startsWith("/") ? "/" : ".";
  return path.slice(0, cut).replace(/\/+$/, "") || "/";
}
export function basename(path: string, suffix?: string): string {
  const name = path.replace(/\/+$/, "").split("/").pop() || "";
  return suffix && name !== suffix && name.endsWith(suffix) ? name.slice(0, -suffix.length) : name;
}
export function extname(path: string): string {
  const name = basename(path), dot = name.lastIndexOf(".");
  return dot <= 0 ? "" : name.slice(dot);
}
export function relative(from: string, to: string): string {
  const a = resolve(from).split("/").filter(Boolean), b = resolve(to).split("/").filter(Boolean);
  let same = 0;
  while (same < a.length && same < b.length && a[same] === b[same]) same++;
  return a.slice(same).map(() => "..").concat(b.slice(same)).join("/");
}
export function parse(path: string): any {
  const base = basename(path), ext = extname(path), dir = dirname(path);
  return { root: path.startsWith("/") ? "/" : "", dir: dir === "." && !path.startsWith(".") ? "" : dir, base, ext, name: ext ? base.slice(0, -ext.length) : base };
}
export function format(p: any): string {
  const base = p.base || (p.name || "") + (p.ext || ""), dir = p.dir || p.root || "";
  return !dir ? base : dir.endsWith("/") ? dir + base : dir + "/" + base;
}
const path = { sep, delimiter, normalize, join, resolve, isAbsolute, dirname, basename, extname, relative, parse, format };
export const posix = path;
export default Object.assign({ posix }, path);
