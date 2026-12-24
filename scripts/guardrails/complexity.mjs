// The complexity check behind scripts/complexity.sh, which says how to run it.
//
// Blood's numbers are its compiler's own (`blood map`), JavaScript's are oxlint's. Both start at one
// and count each `if`, loop, `&&`, `||` and further match arm or `case`; oxlint also counts `?.`, `??` and default values.
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT, Report, files } from "./lib.mjs";

const MOST = 20;
const OXLINT = "oxlint@1.99.0";
const KNOWN = `${ROOT}/scripts/guardrails/complexity.json`;
const GENERATED = /\.d\.ts$|\/dist\/|^plugins\/emoji\/data\.js$/;

/** A tool's JSON. Linters exit non-zero for findings, so what counts is whether it printed any. */
function json(command, args) {
  const ran = spawnSync(command, args, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 });
  try {
    return JSON.parse(ran.stdout);
  } catch {
    throw new Error(`${command} gave no answer: ${ran.error?.message ?? (ran.stderr || ran.stdout).trim()}`);
  }
}

/** Every Blood function in app/ and libs/, as `{ key, file, cc }`. A layer's number is the sum of its functions, so it is left out. */
function measureBlood() {
  const packages = readdirSync(`${ROOT}/libs`).filter((name) => existsSync(`${ROOT}/libs/${name}/package.blood`));
  const map = json("blood", ["map", "app", ...packages.map((name) => `libs/${name}`), "--hotspots", "--limit", "1000000", "--json"]);
  const defs = map.hotspots?.find((list) => list.metric === "cc")?.defs;
  if (!defs) throw new Error(`blood map: ${map.message ?? "no complexity in its answer"}`);
  return defs.filter((def) => def.kind !== "layer").map(({ name, file, cc }) => ({ key: name, file, cc }));
}

/** Every JavaScript and TypeScript function that branches at all, as `{ key, file, cc }`. */
function measureJs() {
  const sources = files().filter((f) => /\.([cm]?[jt]s|[jt]sx)$/.test(f) && !GENERATED.test(f));
  const scratch = mkdtempSync(join(tmpdir(), "complexity-"));
  try {
    const config = join(scratch, "oxlint.json");
    writeFileSync(config, JSON.stringify({ plugins: [], categories: { correctness: "off" }, rules: { complexity: ["error", { max: 1 }] } }));
    const [command, ...args] = process.versions.bun ? [process.execPath, "x", OXLINT] : ["npx", "-y", OXLINT];
    const found = json(command, [...args, "-c", config, "--no-ignore", "--format", "json", ...sources]).diagnostics;
    return named(found.map(readFinding));
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

function readFinding({ message, filename, labels }) {
  const [, what, cc] = /^(.*) has a complexity of (\d+)/i.exec(message) ?? [];
  if (!cc) throw new Error(`oxlint said something else about ${filename}: ${message}`);
  const name = /[`'"](.+)[`'"]/.exec(what)?.[1] ?? what.toLowerCase();
  return { name, file: filename, line: labels?.[0]?.span.line, cc: Number(cc) };
}

/** Functions that share a name in one file, nameless ones above all, are numbered from the most complex down. */
function named(found) {
  const seen = new Map();
  return found.sort((a, b) => b.cc - a.cc).map(({ name, file, line, cc }) => {
    const key = `${file} ${name}`;
    const nth = (seen.get(key) ?? 0) + 1;
    seen.set(key, nth);
    return { key: nth === 1 ? key : `${key} #${nth}`, file: line ? `${file}:${line}` : file, cc };
  });
}

/** Holds what was measured against what is known. Returns the known numbers as they could be now. */
function compare(report, measured, known) {
  const now = {};
  let simpler = Object.keys(known).length;
  for (const { key, file, cc } of measured) {
    const allowed = known[key] ?? MOST;
    if (cc > allowed) report.error(`${key} is ${cc}, may be ${allowed} (${file})`);
    if (key in known && cc > MOST) {
      now[key] = Math.min(cc, allowed);
      if (cc >= allowed) simpler -= 1;
    }
  }
  return { now, simpler };
}

const sorted = (numbers) => Object.fromEntries(Object.entries(numbers).sort(([a], [b]) => (a < b ? -1 : 1)));

function check(language, measure, known, update) {
  const report = new Report(`complexity-${language}`);
  const measured = measure();
  if (!measured.length) throw new Error(`nothing measured for ${language}`);
  const { now, simpler } = compare(report, measured, known[language]);
  if (update) known[language] = sorted(now);
  else if (simpler) console.log(`  ${simpler} got simpler or went away: scripts/complexity.sh ${language} --update keeps it so`);
  return report.finish();
}

const MEASURES = { js: measureJs, blood: measureBlood };
const args = process.argv.slice(2);
const update = args.includes("--update");
const asked = args.filter((arg) => arg !== "--update");
const wrong = asked.find((arg) => !(arg in MEASURES));
if (wrong) {
  console.error(`complexity: no such check: ${wrong} (js, blood, --update)`);
  process.exit(2);
}
const known = JSON.parse(readFileSync(KNOWN, "utf8"));
const results = (asked.length ? asked : Object.keys(MEASURES)).map((language) => check(language, MEASURES[language], known, update));
if (update) writeFileSync(KNOWN, `${JSON.stringify(known, null, 2)}\n`);
if (!results.every(Boolean)) {
  console.error("Split the function, or give its parts names. If it was only renamed, rename it in scripts/guardrails/complexity.json.");
  process.exit(1);
}
