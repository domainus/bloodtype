// Shared helpers for the guardrail scripts.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

export const ROOT = execFileSync("git", ["rev-parse", "--show-toplevel"], { encoding: "utf8" }).trim();

/** Every tracked (and untracked, not ignored) file, relative to the root. */
export function files() {
  const out = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard"], { cwd: ROOT, encoding: "utf8" });
  return out.split("\n").filter(Boolean);
}

export function read(rel) {
  return readFileSync(`${ROOT}/${rel}`, "utf8");
}

// Removes line and block comments and the contents of string literals, so scans do not match them.
export function stripRust(src) {
  return src
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/\/\/.*$/gm, "")
    .replace(/"(?:\\.|[^"\\])*"/g, '""');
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
