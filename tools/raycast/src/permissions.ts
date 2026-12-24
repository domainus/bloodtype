// Guesses a plugin's permissions from what its source names. A guess errs towards listing one:
// Blood Type still asks the user the first time most of them are used.
import { isPermission } from "./contract";
import type { Report } from "./diagnostics";

const USES: [string, RegExp][] = [
  ["clipboard.write", /\bAction\.(CopyToClipboard|Paste)\b|\bClipboard\.(copy|paste|clear)\b/],
  ["clipboard.read", /\bClipboard\.(read|readText)\b/],
  ["files.search", /\bAction\.(ShowInFinder|RevealInFinder)\b|\bshowInFinder\b/],
  ["files.trash", /\bAction\.Trash\b|\btrash\s*\(/],
  ["selection", /\bgetSelected(Text|FinderItems)\b/],
  ["process", /["'](node:)?(child_process|fs|fs\/promises)["']|\brunAppleScript\b|\buseExec\b/],
  ["bloodtype", /\blaunchCommand\b|\bopen(Extension|Command)Preferences\b|\bAI\.ask\b/],
];
const FETCHES = /\bfetch\s*\(|\buseFetch\b|["'](node-fetch|cross-fetch)["']/;

/** Comments out, so an address in one asks for nothing. Strings may hold `//` after a colon. */
const code = (source: string) => source.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:\\])\/\/.*$/gm, "$1");

export function permissionsOf(sources: string[], given: string[], report: Report): string[] {
  const all = sources.map(code).join("\n");
  const found = new Set<string>();
  for (const [name, use] of USES) if (use.test(all)) found.add(name);
  if (FETCHES.test(all)) {
    for (const m of all.matchAll(/https?:\/\/([A-Za-z0-9.-]+)/g)) {
      const host = m[1].toLowerCase().replace(/\.+$/, "");
      // `https://api.${region}.example.com` names no host.
      if (host && all[m.index! + m[0].length] !== "$") found.add("net:" + host);
    }
    if (/https?:\/\/[A-Za-z0-9.-]*\$\{/.test(all)) report.warn("A request's host is computed: list each one with --permission net:<host>");
    else if (![...found, ...given].some((p) => p.startsWith("net:"))) report.warn("The extension makes requests, but no host was found in its source: list each one with --permission net:<host>");
  }
  for (const p of given) {
    if (isPermission(p)) found.add(p);
    else report.error(`"${p}" isn't a Blood Type permission (see docs/api.md#permissions)`);
  }
  return [...found].sort();
}
