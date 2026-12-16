// File-size ratchet (ARCHITECTURE.md §4, after anomalyco/opencode packages/desktop
// `scripts/guardrails/file-size.mjs`). Every .rs file in apps/, crates/ and features/ stays
// <= SOFT_MAX lines. A file that was already over when the ratchet started is listed in
// scripts/file-size-exceptions.txt with its size then: it may shrink, never grow past its entry,
// and never past HARD_MAX. When a listed file gets smaller, this check lowers its entry itself
// (or drops it once the file is back under SOFT_MAX), so the room it gave up can't be taken back:
// commit the rewritten list with the change.
import { writeFileSync } from "node:fs";
import { ROOT, Report, files, read } from "./lib.mjs";

const SOFT_MAX = 600;
const HARD_MAX = 800;
const LIST = "scripts/file-size-exceptions.txt";

const lineCount = (src) => src.split("\n").length - (src.endsWith("\n") ? 1 : 0);

function readList() {
  const ceilings = new Map();
  for (const raw of read(LIST).split("\n")) {
    const line = raw.trim();
    if (!line || line.startsWith("#")) continue;
    const [n, path] = line.split(/\s+/);
    ceilings.set(path, Number(n));
  }
  return ceilings;
}

function writeList(ceilings) {
  const head = read(LIST).split("\n").filter((l) => l.startsWith("#"));
  const rows = [...ceilings].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([p, n]) => `${n} ${p}`);
  writeFileSync(`${ROOT}/${LIST}`, [...head, ...rows].join("\n") + "\n");
}

export function fileSizeCheck() {
  const r = new Report("file-size");
  const ceilings = readList();
  const rs = new Set(files().filter((f) => f.endsWith(".rs") && /^(apps|crates|features)\//.test(f)));
  const tightened = [];
  for (const f of rs) {
    const lines = lineCount(read(f));
    const ceiling = ceilings.get(f);
    if (lines > HARD_MAX) r.error(`${f} has ${lines} lines (hard max ${HARD_MAX}): split it`);
    else if (ceiling === undefined) {
      if (lines > SOFT_MAX) r.error(`${f} has ${lines} lines (max ${SOFT_MAX}): split it into private submodules`);
    } else if (lines > ceiling) r.error(`${f} has ${lines} lines, past its ratchet of ${ceiling} (${LIST}): it may only shrink, so split it`);
    else if (lines < ceiling) {
      if (lines <= SOFT_MAX) ceilings.delete(f);
      else ceilings.set(f, lines);
      tightened.push(`${f}: ${ceiling} -> ${lines <= SOFT_MAX ? "off the list" : lines}`);
    }
  }
  for (const f of [...ceilings.keys()]) if (!rs.has(f)) { ceilings.delete(f); tightened.push(`${f}: gone, off the list`); }
  if (tightened.length) {
    writeList(ceilings);
    for (const t of tightened) console.log(`  ↓ ratchet tightened, commit ${LIST}: ${t}`);
  }
  return r.finish();
}
