// `node:querystring`.
export function escape(text: any): string { return encodeURIComponent(String(text)); }
/** Leaves what isn't valid percent-encoding as it is. */
export function unescape(text: string): string { try { return decodeURIComponent(text); } catch { return text; } }

const plain = (v: any): string => (typeof v === "string" || typeof v === "boolean" || (typeof v === "number" && isFinite(v)) ? String(v) : "");

export function stringify(values: any, sep = "&", eq = "=", options?: any): string {
  const encode = (options && options.encodeURIComponent) || escape;
  const out: string[] = [];
  for (const name of Object.keys(values || {})) {
    const all = Array.isArray(values[name]) ? values[name] : [values[name]];
    for (const v of all) out.push(encode(name) + eq + encode(plain(v)));
  }
  return out.join(sep);
}

export function parse(text: string, sep = "&", eq = "=", options?: any): Record<string, string | string[]> {
  const decode = (options && options.decodeURIComponent) || unescape;
  const most = options && options.maxKeys !== undefined ? options.maxKeys : 1000;
  const out: any = {};
  const pairs = String(text || "").split(sep).filter((p) => p !== "");
  for (const pair of most > 0 ? pairs.slice(0, most) : pairs) {
    const at = pair.indexOf(eq);
    const part = (s: string) => decode(s.split("+").join(" "));
    const name = part(at < 0 ? pair : pair.slice(0, at));
    const value = at < 0 ? "" : part(pair.slice(at + eq.length));
    if (!Object.prototype.hasOwnProperty.call(out, name)) out[name] = value;
    else if (Array.isArray(out[name])) out[name].push(value);
    else out[name] = [out[name], value];
  }
  return out;
}
export { stringify as encode, parse as decode };
export default { escape, unescape, stringify, parse, encode: stringify, decode: parse };
