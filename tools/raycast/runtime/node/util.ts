// The parts of `node:util` extensions use.

/** The key `promisify` looks for, a plain one because Psychoscript has no `Symbol.for`. */
export const customPromisify = "$promisify";

export function promisify(fn: any): (...args: any[]) => Promise<any> {
  if (fn[customPromisify]) return fn[customPromisify];
  return (...args) => new Promise((resolve, reject) => { fn(...args, (e: any, value: any) => (e ? reject(e) : resolve(value))); });
}
export function inspect(value: any): string {
  if (typeof value === "string") return "'" + value + "'";
  if (value instanceof Error) return value.stack || String(value);
  if (typeof value === "function") return "[Function: " + (value.name || "anonymous") + "]";
  if (value === null || typeof value !== "object") return String(value);
  try { return JSON.stringify(value, null, 2); } catch { return String(value); }
}
export function format(first?: any, ...rest: any[]): string {
  const shown = (v: any) => (typeof v === "string" ? v : inspect(v));
  if (typeof first !== "string") return [first].concat(rest).map(shown).join(" ");
  const text = first.replace(/%([sdifjoO%])/g, (whole, kind) => {
    if (kind === "%") return "%";
    if (!rest.length) return whole;
    const v = rest.shift();
    if (kind === "s") return shown(v);
    if (kind === "j") return JSON.stringify(v);
    if (kind === "d" || kind === "f") return String(Number(v));
    return kind === "i" ? String(parseInt(v, 10)) : inspect(v);
  });
  return [text].concat(rest.map(shown)).join(" ");
}
export const isDeepStrictEqual = (a: any, b: any): boolean => JSON.stringify(a) === JSON.stringify(b);
export const stripVTControlCharacters = (text: string): string => text.replace(/\u001b\[[0-9;]*[A-Za-z]/g, "");
export default { promisify, inspect, format, isDeepStrictEqual, stripVTControlCharacters };
