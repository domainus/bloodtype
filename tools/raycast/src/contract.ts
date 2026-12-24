// What Blood Type's contract says a manifest may hold.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

export const REPO = resolve(import.meta.dir, "../../..");
const contract = JSON.parse(readFileSync(join(REPO, "contract/contract.json"), "utf8"));

export const CONTRACT: string = contract.contract;
const NAMES: string[] = contract.permissions.map((p: any) => p.name);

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
