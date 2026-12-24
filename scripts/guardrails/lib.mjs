// Shared helpers for the guardrail scripts.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";

export const ROOT = execFileSync("git", ["rev-parse", "--show-toplevel"], { encoding: "utf8" }).trim();

/** Every tracked (and untracked, not ignored) file still there, relative to the root. */
export function files() {
  const out = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard"], { cwd: ROOT, encoding: "utf8" });
  return out.split("\n").filter((f) => f && existsSync(`${ROOT}/${f}`));
}

export function read(rel) {
  return readFileSync(`${ROOT}/${rel}`, "utf8");
}

export class Report {
  constructor(name) { this.name = name; this.errors = []; }
  error(msg) { this.errors.push(msg); }
  finish() {
    for (const e of this.errors) console.error(`  ✗ ${e}`);
    console.log(`${this.errors.length ? "FAIL" : "ok  "} ${this.name}`);
    return this.errors.length === 0;
  }
}
