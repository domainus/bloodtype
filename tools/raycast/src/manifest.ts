// Reads a Raycast extension's package.json into what the plugin needs, and says what is wrong
// with it.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import type { CommandConfig, Config, Pref, ToolConfig, WidgetConfig } from "../runtime/host";
import type { Report } from "./diagnostics";
import { builtinIds } from "./contract";
import { toolInput } from "./tool-input";
import { findSignIns, permissionsUsed } from "./signin";

export interface Extension {
  dir: string;
  config: Config;
  description: string;
  /** The module of each command, by its name; of a tool or widget by `tools/<name>` or `widgets/<name>`. */
  entries: Record<string, string>;
  /** `package.json`'s own `bloodtype.permissions`, and what sign-ins and a few parts of the API need. */
  permissions: string[];
}

const KEBAB = /^[a-z][a-z0-9]*(-[a-z0-9]+)*$/;
const COMMAND = /^[A-Za-z0-9][A-Za-z0-9_-]*$/;

export function kebab(name: string): string {
  return name.replace(/^@[^/]*\//, "").replace(/([a-z0-9])([A-Z])/g, "$1-$2").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^[^a-z]+|-+$/g, "");
}

/** Every file under `dir`, by its path from there. */
export function filesUnder(dir: string): string[] {
  if (!existsSync(dir)) return [];
  const out: string[] = [];
  const visit = (at: string) => {
    for (const name of readdirSync(at).sort()) {
      if (name === ".DS_Store" || name === "node_modules") continue;
      const path = join(at, name);
      if (statSync(path).isDirectory()) visit(path);
      else out.push(relative(dir, path));
    }
  };
  visit(dir);
  return out;
}

export function readExtension(dir: string, report: Report, givenId?: string): Extension {
  const file = join(dir, "package.json");
  let pkg: any = null;
  if (!existsSync(file)) report.error(`${dir} has no package.json: give the folder of a Raycast extension`);
  else {
    try { pkg = JSON.parse(readFileSync(file, "utf8")); } catch (e: any) { report.error(`package.json isn't valid JSON: ${e.message}`); }
  }
  report.check();
  if (pkg === null || typeof pkg !== "object" || Array.isArray(pkg)) report.error("package.json must hold an object");
  report.check();
  for (const key of ["name", "title"]) if (typeof pkg[key] !== "string" || !pkg[key].trim()) report.error(`package.json: \`${key}\` must be a non-empty string`);
  const listed = (kind: string): any[] => (Array.isArray(pkg[kind]) ? pkg[kind] : []);
  if (!["commands", "tools", "widgets"].some((kind) => listed(kind).length)) report.error("package.json: `commands` must list at least one command");
  report.check();

  const id = givenId || kebab(pkg.name);
  if (!KEBAB.test(id)) report.error(`"${id}" can't be a plugin id: it must be lowercase kebab-case (use --id)`);
  if (builtinIds().includes(id)) report.error(`"${id}" is the id of a built-in plugin: choose another with --id`);

  const assets = filesUnder(join(dir, "assets"));
  const image = (name: any): any => {
    if (typeof name !== "string" || !name) return undefined;
    if (assets.includes(name)) {
      const dark = name.replace(/(\.[^.]+)$/, "@dark$1");
      return assets.includes(dark) ? { asset: `assets/${name}`, dark: { asset: `assets/${dark}` } } : { asset: `assets/${name}` };
    }
    if (/\.[a-z0-9]+$/i.test(name)) { report.warn(`The icon ${name} isn't in assets/`); return undefined; }
    return name; // An emoji.
  };
  const icon = image(pkg.icon);

  const commands: CommandConfig[] = [];
  const entries: Record<string, string> = {};
  listed("commands").forEach((c: any, i: number) => {
    const where = c && typeof c.name === "string" ? `Command "${c.name}"` : `Command ${i + 1}`;
    if (!c || typeof c.name !== "string" || !COMMAND.test(c.name)) { report.error(`${where}: \`name\` must be letters, digits, "-" and "_"`); return; }
    if (typeof c.title !== "string" || !c.title.trim()) { report.error(`${where}: \`title\` must be a non-empty string`); return; }
    if (commands.some((x) => x.name === c.name)) { report.error(`${where} is listed twice`); return; }
    if (c.mode !== "view" && c.mode !== "no-view" && c.mode !== "menu-bar") { report.error(`${where}: \`mode\` must be "view", "no-view" or "menu-bar", not ${JSON.stringify(c.mode)}`); return; }
    const entry = findEntry(dir, c.name);
    if (!entry) { report.error(`${where}: no src/${c.name}.tsx, .ts, .jsx or .js`); return; }
    entries[c.name] = entry;
    if (c.mode === "menu-bar") report.warn(`${where} is for the menu bar: it becomes a list that root search opens, and a setting puts it in the menu bar too`);
    if (c.interval !== undefined && c.mode === "view") report.warn(`${where}: \`interval\` works only for a "no-view" command`);
    commands.push({
      name: c.name, title: c.title, subtitle: typeof c.subtitle === "string" && c.subtitle ? c.subtitle : pkg.title, mode: c.mode,
      keywords: Array.isArray(c.keywords) ? c.keywords.map(String) : [], icon: image(c.icon) || icon,
      arguments: readArguments(c.arguments, where, report), preferences: readPreferences(c.preferences, `command.${c.name}.`, where, report),
      interval: c.mode !== "view" ? readInterval(c.interval, where, report) : undefined,
    });
  });
  const instructions = listed("tools").length ? readAi(dir, pkg.ai, report) : undefined;
  const parts = (kind: "tools" | "widgets"): any[] => listed(kind).flatMap((t: any) => {
    const where = `${kind === "tools" ? "Tool" : "Widget"} "${t && t.name}"`;
    if (!t || typeof t.name !== "string" || !COMMAND.test(t.name) || typeof t.title !== "string" || !t.title.trim()) { report.warn(`${where} is left out: it needs a \`name\` and a \`title\``); return []; }
    const entry = findEntry(dir, `${kind}/${t.name}`);
    if (!entry || entries[`${kind}/${t.name}`]) { report.warn(`${where} is left out: ${entry ? "it is listed twice" : `no src/${kind}/${t.name}.tsx, .ts, .jsx or .js`}`); return []; }
    entries[`${kind}/${t.name}`] = entry;
    return [{ name: t.name, title: t.title, description: String(t.description || t.title), preferences: readPreferences(t.preferences, `${kind}.${t.name}.`, where, report), from: t, entry, where }];
  });
  const tools: ToolConfig[] = parts("tools").map(({ from, entry, where, ...t }, i) => {
    const source = readFileSync(entry, "utf8"), input = toolInput(source);
    if (!input && /export\s+default\s+(async\s+)?(function\s*\w*\s*)?\(\s*[^)\s]/.test(source)) report.warn(`${where}: the type of its input couldn't be read, so the model gets only the description`);
    // Whether it really has one is seen when it is called.
    return { ...t, input, instructions: i === 0 ? instructions : undefined, asks: /\bconfirmation\b|export\s*\*/.test(source) };
  });
  const widgets: WidgetConfig[] = parts("widgets").map(({ from, entry, where, ...w }) => ({ ...w, icon: image(from.icon) || icon, interval: readInterval(from.interval, where, report) }));
  if (!commands.length && !tools.length && !widgets.length && !report.all.some((d) => d.level === "error")) report.error("No command is left to build");
  const names = commands.map((c) => c.name).concat(commands.filter((c) => c.arguments.length && c.mode !== "no-view").map((c) => c.name + "-view"), "raycast-pushed", "raycast-menu");
  const twice = names.find((n, i) => names.indexOf(n) !== i);
  if (twice) report.error(`Two views would have the id "${twice}": rename that command`);

  const preferences = readPreferences(pkg.preferences, "extension.", "The extension", report);
  const sources = filesUnder(join(dir, "src")).filter((f) => /\.[cm]?[jt]sx?$/.test(f) && !/\.(test|spec)\./.test(f)).map((f) => readFileSync(join(dir, "src", f), "utf8"));
  const found = findSignIns(sources, pkg.title, preferences.concat(...[...commands, ...tools, ...widgets].map((c) => c.preferences)));
  for (const w of found.warnings) report.warn(w);
  preferences.push(...found.preferences);
  const permissions = pkg.bloodtype && Array.isArray(pkg.bloodtype.permissions) ? pkg.bloodtype.permissions.map(String) : [];
  report.check();
  const owner = [pkg.owner, pkg.author && pkg.author.name, pkg.author].find((v) => typeof v === "string") || "";
  return {
    dir, entries, permissions: permissions.concat(found.permissions, permissionsUsed(sources)), description: typeof pkg.description === "string" ? pkg.description : pkg.title,
    config: { id, name: pkg.name, title: pkg.title, owner, version: typeof pkg.version === "string" ? pkg.version : "1.0.0", preferences, commands, tools: tools.length ? tools : undefined, widgets: widgets.length ? widgets : undefined, assets, signIns: found.signIns.length ? found.signIns : undefined },
  };
}

/** What the extension tells the model about its tools: `ai` in package.json, or a file of that name beside it. */
function readAi(dir: string, given: any, report: Report): string | undefined {
  let ai = given;
  for (const name of ["ai.json", "ai.yaml", "ai.yml", "ai.json5"]) {
    if (ai || !existsSync(join(dir, name))) continue;
    // YAML holds JSON too.
    try { ai = (Bun as any).YAML.parse(readFileSync(join(dir, name), "utf8")); } catch (e: any) { report.warn(`${name} can't be read: ${e.message}`); }
  }
  if (ai && ai.mcp) report.warn("Its MCP server is left out: add it to OpenCode yourself");
  return ai && typeof ai.instructions === "string" ? ai.instructions : undefined;
}

/** `src/<name>`, or `src/<name>/index`, with any extension Raycast takes. */
function findEntry(dir: string, name: string): string | undefined {
  for (const base of [name, `${name}/index`]) {
    for (const ext of ["tsx", "ts", "jsx", "js"]) if (existsSync(join(dir, "src", `${base}.${ext}`))) return join(dir, "src", `${base}.${ext}`);
  }
  return undefined;
}

function choices(data: any): { title: string; value: string }[] {
  const all = (Array.isArray(data) ? data : []).filter((d) => d && d.value !== undefined).map((d) => ({ title: String(d.title === undefined ? d.value : d.title), value: String(d.value) }));
  // A preference is picked by its title, so two of a kind need telling apart.
  return all.map((d, i) => (all.findIndex((o) => o.title === d.title) === i ? d : { title: `${d.title} (${d.value})`, value: d.value }));
}

function readArguments(given: any, where: string, report: Report): any[] {
  if (given === undefined) return [];
  if (!Array.isArray(given) || given.length > 3) { report.error(`${where}: \`arguments\` must be a list of at most three`); return []; }
  return given.map((a: any) => {
    const type = a && a.type;
    if (!a || typeof a.name !== "string" || !["text", "password", "dropdown"].includes(type)) report.error(`${where}: an argument needs a \`name\` and a \`type\` (text, password, dropdown)`);
    const data = type === "dropdown" ? choices(a.data) : undefined;
    if (data && !data.length) report.error(`${where}: dropdown argument "${a.name}" needs \`data\``);
    return { name: a && a.name, placeholder: (a && a.placeholder) || (a && a.name), type, required: !!a && a.required === true, data };
  });
}

const PREFERENCES = ["textfield", "password", "checkbox", "dropdown", "appPicker", "file", "directory"];

function readPreferences(given: any, prefix: string, where: string, report: Report): Pref[] {
  if (given === undefined) return [];
  if (!Array.isArray(given)) { report.error(`${where}: \`preferences\` must be a list`); return []; }
  const out: Pref[] = [];
  for (const p of given) {
    if (!p || typeof p.name !== "string" || !PREFERENCES.includes(p.type)) { report.error(`${where}: a preference needs a \`name\` and a \`type\` (${PREFERENCES.join(", ")})`); continue; }
    if (["appPicker", "file", "directory"].includes(p.type)) report.warn(`${where}: preference "${p.name}" (${p.type}) becomes a text field`);
    const data = p.type === "dropdown" ? choices(p.data) : [];
    if (p.type === "dropdown" && !data.length) report.error(`${where}: dropdown preference "${p.name}" needs \`data\``);
    const plain = p.default !== null && typeof p.default === "object" ? p.default.macOS : p.default;
    out.push({
      name: p.name, id: prefix + p.name, type: p.type, title: p.title || p.label || p.name, required: p.required === true, default: plain, data,
      description: [p.title && p.label !== p.title ? p.label : "", p.description].filter(Boolean).join(". ") || undefined,
    } as Pref);
  }
  return out;
}

function readInterval(given: any, where: string, report: Report): string | undefined {
  if (given === undefined) return undefined;
  if (typeof given === "string" && /^\d+[smhd]$/.test(given)) return given;
  report.error(`${where}: \`interval\` must be a number and a unit ("90s", "10m", "12h", "1d")`);
  return undefined;
}
