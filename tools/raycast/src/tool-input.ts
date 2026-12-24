// The JSON Schema of an AI tool's input. Raycast derives it from the type of the tool's one parameter
// with the TypeScript compiler; this reads the same type from the source text: object types with
// comments, unions of literals, arrays and names from the same file. Anything else is left open.

/** The source with strings and comments kept, read token by token. */
type Token = { text: string; doc?: string };

function tokens(source: string): Token[] {
  const out: Token[] = [];
  let doc: string | undefined;
  for (const [text] of source.matchAll(/\/\*[\s\S]*?\*\/|\/\/[^\n]*|"(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|`(?:[^`\\]|\\.)*`|=>|[A-Za-z_$][\w$]*|\d[\w.]*|\S/g)) {
    if (text.startsWith("/*") || text.startsWith("//")) {
      const said = text.replace(/^\/\*+|\*\/$|^\/\/+/g, "").split("\n").map((l) => l.replace(/^\s*\* ?/, "").trim()).join(" ").replace(/\s+/g, " ").trim();
      // Several line comments in a row are one text.
      doc = text.startsWith("//") && doc ? `${doc} ${said}` : said;
    } else {
      out.push({ text, doc });
      doc = undefined;
    }
  }
  return out;
}

const NAME = /^[A-Za-z_$][\w$]*$/;
const PLAIN: Record<string, any> = { string: { type: "string" }, number: { type: "number" }, boolean: { type: "boolean" }, Date: { type: "string" } };

class Types {
  at = 0;
  open: string[] = [];
  constructor(readonly all: Token[]) {}

  peek(): string { return this.at < this.all.length ? this.all[this.at].text : ""; }
  eat(text: string): boolean { if (this.peek() !== text) return false; this.at++; return true; }

  type(): any {
    this.eat("|");
    const parts = [this.one()];
    while (this.eat("|")) parts.push(this.one());
    const real = parts.filter((p) => p !== null);
    if (real.length === 1) return real[0];
    if (real.length && real.every((p) => "const" in p)) return { type: typeof real[0].const, enum: real.map((p) => p.const) };
    // `boolean` beside literals and the like: any of them.
    return real.length && real.every((p) => Object.keys(p).length) ? { anyOf: real } : {};
  }

  /** One part of a union; null for `null` and `undefined`. */
  one(): any {
    const { text } = this.all[this.at] || { text: "" };
    let made: any = {};
    if (text === "{") made = this.object();
    else if (text === "(") { this.at++; made = this.type(); if (!this.eat(")")) throw new Error("not read"); }
    else if (/^["'`]/.test(text)) { this.at++; made = { const: text.slice(1, -1).replace(/\\(.)/g, "$1") }; }
    else if (/^\d/.test(text)) { this.at++; made = { const: Number(text) }; }
    else if (text === "true" || text === "false") { this.at++; made = { const: text === "true" }; }
    else if (text === "null" || text === "undefined") { this.at++; made = null; }
    else if (NAME.test(text)) {
      this.at++;
      if ((text === "Array" || text === "ReadonlyArray") && this.eat("<")) { made = { type: "array", items: this.type() }; if (!this.eat(">")) throw new Error("not read"); }
      else if (this.peek() === "<" || this.peek() === ".") throw new Error("not read");
      else made = PLAIN[text] || this.named(text);
    } else throw new Error("not read");
    while (this.peek() === "[" && this.all[this.at + 1]?.text === "]") { this.at += 2; made = { type: "array", items: made || {} }; }
    return made && made.const !== undefined ? made : made && { ...made };
  }

  object(): any {
    this.at++;
    const properties: Record<string, any> = {}, required: string[] = [];
    while (!this.eat("}")) {
      const { doc } = this.all[this.at] || {};
      this.eat("readonly");
      const name = this.peek().replace(/^["']|["']$/g, "");
      this.at++;
      const optional = this.eat("?");
      if (!/^[\w$-]+$/.test(name) || !this.eat(":")) throw new Error("not read");
      const type = this.field();
      const value = "const" in type ? { type: typeof type.const, enum: [type.const] } : type;
      properties[name] = doc ? { ...value, description: doc } : value;
      if (!optional) required.push(name);
      if (!this.eat(";")) this.eat(",");
    }
    return { type: "object", properties, required };
  }

  /** A property's type; one that can't be read is left open. */
  field(): any {
    const from = this.at;
    try {
      const type = this.type() || {};
      if ([";", ",", "}"].includes(this.peek()) || this.all[this.at + 1]?.text === ":" || this.all[this.at + 1]?.text === "?") return type;
    } catch { /* Passed over below. */ }
    this.at = from;
    for (let depth = 0; this.at < this.all.length; this.at++) {
      const text = this.peek();
      if (!depth && [";", ",", "}"].includes(text)) break;
      if ("{[(<".includes(text)) depth++;
      else if ("}])>".includes(text)) depth--;
    }
    return {};
  }

  /** `type X = …` or `interface X { … }` of the same file. */
  named(name: string): any {
    if (this.open.includes(name)) return {};
    const i = this.all.findIndex((t, n) => t.text === name && ["type", "interface"].includes(this.all[n - 1]?.text));
    if (i < 0) return {};
    const back = this.at;
    this.open.push(name);
    this.at = i + 1;
    try {
      if (this.all[i - 1].text === "type" && !this.eat("=")) return {};
      return this.type() || {};
    } finally { this.at = back; this.open.pop(); }
  }
}

/** Undefined when the tool takes nothing, or its type can't be read here. */
export function toolInput(source: string): any {
  const all = tokens(source), types = new Types(all);
  let i = all.findIndex((t, n) => t.text === "export" && all[n + 1]?.text === "default") + 2;
  if (i < 2) return undefined;
  const word = all[i]?.text;
  // `export default tool;` names a function above.
  if (word !== "async" && word !== "function" && NAME.test(word || "") && all[i + 1]?.text !== "=>") i = all.findIndex((t, n) => t.text === word && ["function", "const", "let"].includes(all[n - 1]?.text));
  while (i >= 0 && i < all.length && all[i].text !== "(") i++;
  // Past the parameter's name or pattern, to its type.
  let depth = 0;
  for (i++; i > 0 && i < all.length; i++) {
    const { text } = all[i];
    if ("{[(".includes(text)) depth++;
    else if (depth && "}])".includes(text)) depth--;
    else if (!depth && text === ")") return undefined;
    else if (!depth && text === ":") {
      types.at = i + 1;
      try {
        const read = types.type();
        return read && Object.keys(read).length ? read : undefined;
      } catch { return undefined; }
    }
  }
  return undefined;
}
