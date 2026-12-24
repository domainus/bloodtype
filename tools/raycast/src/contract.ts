// What Blood Type's contract says a manifest may hold.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

/** The repository, or an installed app's resources, where the translator is `raycast/`. */
const SHIPPED = resolve(import.meta.dir, "../..");
export const REPO = existsSync(join(SHIPPED, "contract.json")) ? SHIPPED : resolve(SHIPPED, "..");
const contract = JSON.parse(readFileSync(join(REPO, REPO === SHIPPED ? "contract.json" : "contract/contract.json"), "utf8"));

export const CONTRACT: string = contract.contract;
const NAMES: string[] = contract.permissions.map((p: any) => p.name);

/** What a permission lets a plugin do, in the contract's words. */
export function meaning(name: string): string {
  const cut = name.indexOf(":") + 1;
  if (cut && name.startsWith("net:")) return `Send requests to ${name.slice(cut)}`;
  const known = contract.permissions.find((p: any) => p.name === name || (cut > 0 && p.name.startsWith(name.slice(0, cut) + "<")));
  return known ? known.doc.replace(/\.$/, "") + (cut ? ` (${name.slice(cut)})` : "") : name;
}

export function isPermission(name: string): boolean {
  if (NAMES.includes(name) && !name.includes("<")) return true;
  const cut = name.indexOf(":") + 1;
  return cut > 0 && cut < name.length && NAMES.some((n) => n.startsWith(name.slice(0, cut) + "<"));
}

/** The ids Blood Type's own plugins hold, which a user's plugin can't take. */
export function builtinIds(): string[] {
  const dir = join(REPO, "plugins");
  return existsSync(dir) ? readdirSync(dir).filter((n) => existsSync(join(dir, n, "plugin.toml"))) : [];
}
