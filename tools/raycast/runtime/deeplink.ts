// `raycast://` links. The scheme is Raycast's and Blood Type doesn't take it over, so a link works
// where the extension itself opens it, and only to the extension's own commands.
import * as host from "./host";

declare const URLSearchParams: any;

export const DeeplinkType = { ScriptCommand: "script-command", Extension: "extension" };

export function createExtensionDeeplink(o: any): string {
  host.warnOnce("Links made with createDeeplink open only from inside this extension. Anywhere else they are Raycast's.");
  const owner = o.ownerOrAuthorName || host.config.owner, extension = o.extensionName || host.config.name;
  const query: string[] = [];
  const add = (name: string, v: any) => { if (v) query.push(name + "=" + encodeURIComponent(typeof v === "string" ? v : JSON.stringify(v))); };
  add("launchType", o.launchType);
  add("arguments", o.arguments);
  add("context", o.context);
  add("fallbackText", o.fallbackText);
  return `raycast://extensions/${encodeURIComponent(owner)}/${encodeURIComponent(extension)}/${encodeURIComponent(o.command)}${query.length ? "?" + query.join("&") : ""}`;
}
export function createScriptCommandDeeplink(o: any): string {
  return `raycast://script-commands/${encodeURIComponent(o.command)}${(o.arguments || []).map((a: string, i: number) => (i ? "&" : "?") + "arguments=" + encodeURIComponent(a)).join("")}`;
}
export function createDeeplink(o: any): string { return o.type === DeeplinkType.ScriptCommand ? createScriptCommandDeeplink(o) : createExtensionDeeplink(o); }

export const isDeeplink = (target: string): boolean => /^(raycast|com\.raycast[\w.-]*):/i.test(target);

export async function followDeeplink(target: string): Promise<void> {
  const link = /^[^:]+:\/\/extensions\/([^/?]+)\/([^/?]+)\/([^/?]+)\/?(?:\?(.*))?$/.exec(target);
  if (!link) {
    host.warnOnce(`${target.split("?")[0]} is a link to a part of Raycast that Blood Type doesn't have, so nothing happens.`);
    return;
  }
  const [, , extension, command, query] = link;
  if (decodeURIComponent(extension) !== host.config.name) throw new Error("This link opens another Raycast extension, which Blood Type can't do");
  const given = new URLSearchParams(query || ""), json = (name: string) => { const v = given.get(name); return v ? JSON.parse(v) : undefined; };
  await host.call("BloodType", "Run", "run", { action: `plugin:${host.config.id}.${decodeURIComponent(command)}`, arguments: json("arguments") || {}, context: json("context") });
}
