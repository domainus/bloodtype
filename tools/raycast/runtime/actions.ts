// `ActionPanel` and its actions as Blood Type's action specs. An action whose whole effect is
// one Blood Type has a kind for uses that kind; one with a callback runs here.
import type { Node } from "./react";
import type { Root } from "./root";
import * as host from "./host";
import * as screens from "./screens";
import { copy, paste, words } from "./clipboard";
import { followDeeplink, isDeeplink } from "./deeplink";
import { toImage } from "./images";

/** Where a panel's callbacks go, and which ids it has used. */
export interface Panel {
  root: Root;
  item: string | null;
  handlers: Map<string, (date?: string) => any>;
  used: Record<string, number>;
  form: { submit: ((values: any) => any) | null; found: boolean } | null;
}

export const handlerKey = (item: string | null, action: string): string => (item === null ? "" : item) + "\n" + action;

const KEYS: Record<string, string> = {
  return: "enter", arrowUp: "up", arrowDown: "down", arrowLeft: "left", arrowRight: "right", pageUp: "pageup", pageDown: "pagedown", deleteForward: "delete",
  ",": "comma", ".": "period", "/": "slash",
};
const MODIFIERS: Record<string, string> = { cmd: "cmd", ctrl: "ctrl", opt: "alt", alt: "alt", shift: "shift", windows: "cmd" };

export function toShortcut(given: any): string | undefined {
  const s = given && given.key ? given : given && (given.macOS || given.Windows);
  if (!s || !s.key) return undefined;
  return (s.modifiers || []).map((m: string) => MODIFIERS[m] || m).concat(KEYS[s.key] || String(s.key).toLowerCase()).join("+");
}

/** `Application` or a name: Blood Type opens an app by its name or path. */
export const appOf = (app: any): string | undefined => (app ? (typeof app === "string" ? app : app.path || app.name) : undefined);

function slug(title: string): string { return title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "") || "action"; }

function idFor(panel: Panel, title: string): string {
  const base = slug(title);
  const n = (panel.used[base] = (panel.used[base] || 0) + 1);
  return n === 1 ? base : base + "-" + n;
}

/** An action that runs here. */
function own(panel: Panel, node: Node, title: string, run: (date?: string) => any, kind?: string): any {
  if (panel.form) {
    // Blood Type submits the form for any action of the plugin's own.
    host.warnOnce(`The action "${title}" isn't shown: a Blood Type form runs only its submit action and built-in ones.`);
    return null;
  }
  const id = idFor(panel, title);
  panel.handlers.set(handlerKey(panel.item, id), run);
  return Object.assign(look(node, title), { kind: kind || "Plugin", id });
}

function look(node: Node, title?: string): any {
  const p = node.props;
  return { title: p.title === undefined ? title : String(p.title), icon: toImage(p.icon), shortcut: toShortcut(p.shortcut), style: p.style === "destructive" ? "destructive" : undefined };
}

/** A built-in kind, unless a callback has to know when it ran, or Blood Type has no such thing (`mine`). */
function builtin(panel: Panel, node: Node, title: string, spec: any, after: any, perform: () => Promise<any>, mine = false): any {
  if ((typeof after !== "function" && !mine) || panel.form) return Object.assign(look(node), spec);
  return own(panel, node, title, async () => {
    await perform();
    return typeof after === "function" ? after() : undefined;
  });
}

function action(node: Node, panel: Panel): any {
  const p = node.props;
  switch (node.kind) {
    case "Action": return own(panel, node, String(p.title || "Action"), () => p.onAction && p.onAction());
    case "Action.CopyToClipboard": {
      const content = words(p.content);
      return builtin(panel, node, "Copy to Clipboard", { kind: "Copy", content }, p.onCopy && (() => p.onCopy(p.content)), () => copy(p.content), !!(p.content && p.content.file));
    }
    case "Action.Paste": {
      const content = words(p.content);
      return builtin(panel, node, "Paste", { kind: "Paste", content }, p.onPaste && (() => p.onPaste(p.content)), () => paste(p.content), !!(p.content && p.content.file));
    }
    case "Action.Open": {
      const target = String(p.target || ""), app = appOf(p.application);
      return builtin(panel, node, "Open", { kind: "Open", target, app }, p.onOpen && (() => p.onOpen(target)), () => openTarget(target, app), isDeeplink(target));
    }
    case "Action.OpenInBrowser": {
      const url = String(p.url || "");
      return builtin(panel, node, "Open in Browser", { kind: "OpenInBrowser", target: url }, p.onOpen && (() => p.onOpen(url)), () => openTarget(url), isDeeplink(url));
    }
    case "Action.OpenWith": return Object.assign(look(node), { kind: "OpenWith", target: String(p.path || "") });
    case "Action.ShowInFinder": {
      const path = String(p.path || "");
      return builtin(panel, node, "Show in Finder", { kind: "ShowInFinder", target: path }, p.onShow && (() => p.onShow(p.path)), () => host.call("Files", "Reveal", path));
    }
    case "Action.Trash": {
      const paths = Array.isArray(p.paths) ? p.paths.map(String) : String(p.paths || "");
      const spec = Object.assign({ kind: "Trash", target: paths });
      return builtin(panel, node, "Move to Trash", spec, p.onTrash && (() => p.onTrash(p.paths)), () => host.call("Files", "Trash", paths));
    }
    case "Action.Push": {
      const title = String(p.title || "Open");
      if (panel.form) return Object.assign(look(node, title), { kind: "Push", view: screens.PUSHED, props: screens.offer(idFor(panel, title), p.target, panel.root, p.onPop) });
      return own(panel, node, title, () => {
        host.navigate(screens.push(p.target, panel.root, p.onPop));
        if (p.onPush) p.onPush();
      });
    }
    case "Action.SubmitForm": {
      if (!panel.form) return null;
      if (panel.form.found) {
        host.warnOnce(`The action "${p.title || "Submit Form"}" isn't shown: a Blood Type form has one submit action.`);
        return null;
      }
      panel.form.found = true;
      panel.form.submit = p.onSubmit || panel.form.submit;
      return Object.assign(look(node, "Submit Form"), { kind: "Plugin", id: "submit" });
    }
    case "Action.PickDate": return own(panel, node, String(p.title || "Pick Date"), (date) => p.onChange && p.onChange(date ? new Date(date) : null), "PickDate");
    case "Action.ToggleQuickLook": return Object.assign(look(node), { kind: "ToggleQuickLook" });
    case "Action.CreateSnippet": {
      const s = p.snippet || {};
      return Object.assign(look(node), { kind: "CreateSnippet", content: String(s.text || ""), name: s.name, keyword: s.keyword });
    }
    case "Action.CreateQuicklink": {
      const q = p.quicklink || {};
      return Object.assign(look(node), { kind: "CreateQuicklink", target: typeof q === "string" ? q : String(q.link || ""), name: q.name });
    }
    default:
      host.warnOnce(`The action "${p.title || node.kind}" isn't shown: Blood Type has nothing like ${node.kind}.`);
      return null;
  }
}

/** A file URL as a path; one that was never encoded as it is. */
function filePath(url: string): string {
  const path = url.replace(/^file:(\/\/(localhost)?)?/i, "");
  try { return decodeURIComponent(path); } catch { return path; }
}

export async function openTarget(target: string, app?: string): Promise<void> {
  if (isDeeplink(target)) return followDeeplink(target);
  if (app) return host.call("Open", "With", target, app);
  if (/^file:/i.test(target)) return host.call("Open", "Path", filePath(target));
  return host.call("Open", /^[a-z][a-z0-9+.-]+:/i.test(target) ? "Url" : "Path", target);
}

function list(nodes: Node[], panel: Panel, inSubmenu: boolean): any[] {
  const out: any[] = [];
  for (const node of nodes) {
    if (node.kind === "ActionPanel.Section" || (node.kind === "ActionPanel.Submenu" && inSubmenu)) {
      // Blood Type's submenus go one level deep: one inside another becomes a section.
      const actions = list(node.children, panel, inSubmenu).filter((a) => a.section === undefined);
      if (actions.length) out.push({ section: String(node.props.title || ""), actions });
    } else if (node.kind === "ActionPanel.Submenu") {
      const actions = list(node.children, panel, true);
      if (actions.length) out.push(Object.assign(look(node, "More"), { kind: "Submenu", actions }));
    } else {
      const spec = action(node, panel);
      if (spec) out.push(spec);
    }
  }
  return out;
}

export function toActions(node: any, panel: Panel): any[] | undefined {
  if (!node || node.kind !== "ActionPanel") return undefined;
  const all = list(node.children, panel, false);
  return all.length ? all : undefined;
}

/** Without their sections: an empty view takes a plain list. */
export function flatten(actions: any[] | undefined): any[] | undefined {
  return actions && ([] as any[]).concat(...actions.map((a) => (a.section === undefined ? [a] : a.actions)));
}
