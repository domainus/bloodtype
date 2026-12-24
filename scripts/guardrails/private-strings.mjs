// Keeps personal details out of the repository (AGENTS.md "keep personal paths, hostnames and
// credentials out of code, scripts and commits"; after anomalyco/opencode packages/desktop
// `scripts/guardrails/private-strings.mjs`). Scans every tracked text file for:
//   1. Home folders with a real name in them: /Users/<name>, /home/<name>, C:\Users\<name>.
//   2. Tailnet hostnames (<host>.ts.net), except *.example.ts.net.
//   3. CGNAT / Tailscale IPv4 addresses (100.64.0.0/10).
//   4. Personal email addresses (gmail, icloud, outlook and the like).
// Placeholders that are fine: /Users/{demo,runner,Shared,you,me,name,user}, /home/{runner,user,demo,you},
// C:\Users\{Public,Default,runneradmin}, and any of these in `$USER` / `<name>` form.
import { readFileSync } from "node:fs";
import { ROOT, Report, files } from "./lib.mjs";

const SKIP = /(^|\/)Cargo\.lock$|\.(png|jpe?g|gif|webp|ico|icns|ttf|otf|woff2?|mp4|mov|zip|psbc|pdf|wasm)$/i;
const OK_USERS = new Set(["demo", "runner", "shared", "you", "me", "name", "user", "username", "public", "default", "runneradmin", "linuxbrew"]);

const RULES = [
  { what: "a personal home folder", re: /(?:\/Users\/|\/home\/|C:\\\\?Users\\\\?)([A-Za-z0-9._-]+)/g, ok: (m) => OK_USERS.has(m[1].toLowerCase()) },
  { what: "a tailnet hostname", re: /\b[a-z0-9-]+(?:\.[a-z0-9-]+)*\.ts\.net\b/gi, ok: (m) => /(^|\.)example\.ts\.net$/i.test(m[0]) },
  { what: "a CGNAT / Tailscale IP", re: /\b100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d{1,3}\.\d{1,3}\b/g, ok: () => false },
  { what: "a personal email address", re: /\b[A-Za-z0-9._%+-]+@(?:gmail|googlemail|icloud|me|mac|outlook|hotmail|live|yahoo|proton|protonmail|fastmail)\.(?:com|me)\b/gi, ok: () => false },
];

export function privateStringsCheck() {
  const r = new Report("private-strings");
  for (const f of files()) {
    if (SKIP.test(f) || f === "scripts/guardrails/private-strings.mjs") continue;
    let src;
    try { src = readFileSync(`${ROOT}/${f}`, "utf8"); } catch { continue; }
    if (src.includes("\0")) continue;
    const lines = src.split("\n");
    lines.forEach((line, i) => {
      for (const rule of RULES) {
        for (const m of line.matchAll(rule.re)) if (!rule.ok(m)) r.error(`${f}:${i + 1}: ${rule.what} (${m[0]}): use a placeholder`);
      }
    });
  }
  return r.finish();
}
