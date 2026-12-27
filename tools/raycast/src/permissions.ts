// Guesses a plugin's permissions from what its source names. A guess errs towards listing one:
// Blood Type still asks the user the first time most of them are used.
import { isRaycasts } from "../runtime/providers";
import { isPermission } from "./contract";
import type { Report } from "./diagnostics";

const USES: [string, RegExp][] = [
  ["clipboard.write", /\bAction\.(CopyToClipboard|Paste)\b|\bClipboard\.(copy|paste|clear)\b/],
  ["clipboard.read", /\bClipboard\.(read|readText)\b/],
  ["files.search", /\bAction\.(ShowInFinder|RevealInFinder)\b|\bshowInFinder\b/],
  ["files.trash", /\bAction\.Trash\b|\btrash\s*\(/],
  ["browser", /\bBrowserExtension\b/],
  ["menubar", /\bMenuBarExtra\b/],
  ["selection", /\bgetSelected(Text|FinderItems)\b/],
  ["process", /["'](node:)?(child_process|fs|fs\/promises)["']|\brunAppleScript\b|\buseExec\b|\brunInTerminal\b|\bprocess\.kill\b/],
  ["bloodtype", /\blaunchCommand\b|\bopen(Extension|Command)Preferences\b|\bAI\.ask\b/],
];
const FETCHES = /\bfetch\s*\(|\buse(Fetch|StreamJSON)\b|["'](node-fetch|cross-fetch)["']/;

/**
 * What npm packages use and Psychoscript hasn't got: it fails when the code runs, which no build sees.
 * Its functions have no `prototype`, so classes written as functions don't work; built-in ones are fine.
 */
const LACKING = /\bnew Proxy\b|\bProxy\.revocable\b|\bIntl\.|\bSymbol\.for\b|\bnew (WeakRef|FinalizationRegistry|SharedArrayBuffer)\b|\bFunction\(\s*["']return this|\b(?!(?:Object|Array|String|Number|Boolean|Function|RegExp|Date|Map|Set|WeakMap|Promise|Symbol|Error|Uint8Array)\b)[A-Za-z_$][\w$]*\.prototype\b/;

/** Comments out, so an address in one asks for nothing. Strings may hold `//` after a colon. */
const code = (source: string) => source.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:\\])\/\/.*$/gm, "$1");

/** The hosts a source names in full, and whether it names one it computes. */
function hostsIn(source: string): { hosts: string[]; computed: boolean } {
  const hosts = new Set<string>();
  for (const m of source.matchAll(/https?:\/\/([A-Za-z0-9.-]+)/g)) {
    const host = m[1].toLowerCase().replace(/\.+$/, "");
    // `https://api.${region}.example.com` names no host.
    if (host && !isRaycasts(`https://${host}`) && source[m.index! + m[0].length] !== "$") hosts.add("net:" + host);
  }
  return { hosts: [...hosts], computed: /https?:\/\/[A-Za-z0-9.-]*\$\{/.test(source) };
}

/**
 * What the extension's own `sources` use is listed. What its npm `packages` seem to use is only
 * warned about: much of a package may never run, and its author isn't the extension's.
 * An extension that runs `outside` the sandbox needs `process` for that, and no host: it reaches the network itself.
 */
export function permissionsOf(sources: string[], packages: Map<string, string[]>, given: string[], report: Report, outside = false): string[] {
  const all = sources.map(code).join("\n");
  const found = new Set<string>();
  for (const [name, use] of USES) if (use.test(all)) found.add(name);
  const own = hostsIn(all);
  if (outside) found.add("process");
  else if (FETCHES.test(all)) {
    for (const host of own.hosts) found.add(host);
    if (own.computed || !own.hosts.length) report.misfit = !given.some((p) => p.startsWith("net:"));
    if (own.computed) report.warn("A request's host is computed: list each one with --permission net:<host>");
    else if (![...found, ...given].some((p) => p.startsWith("net:"))) report.warn("The extension makes requests, but no host was found in its source: list each one with --permission net:<host>");
  }
  for (const p of given) {
    if (isPermission(p)) found.add(p);
    else report.error(`"${p}" isn't a Blood Type permission (see docs/api.md#permissions)`);
  }
  for (const [name, files] of [...packages].sort(([a], [b]) => (a < b ? -1 : 1))) {
    const text = files.map(code).join("\n");
    const uses = USES.filter(([, use]) => use.test(text)).map(([permission]) => permission);
    if (FETCHES.test(text)) {
      // The host may be in the package, or be handed to it by the extension.
      const hosts = hostsIn(text).hosts.concat(own.hosts);
      uses.push(...(hosts.length ? hosts : ["net:<host>"]));
    }
    const missing = [...new Set(uses)].filter((p) => !found.has(p));
    if (missing.includes("process") || LACKING.test(text)) report.misfit = true;
    if (missing.length) report.warn(`The package "${name}" may need permissions that aren't listed. If the extension uses that part of it, add: ${missing.map((p) => `--permission ${p}`).join(" ")}`);
  }
  return [...found].sort();
}
