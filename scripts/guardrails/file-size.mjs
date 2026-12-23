// Every .blood file in app/ and libs/ stays at 600 lines or under: past that, split it.
import { Report, files, read } from "./lib.mjs";

const MOST = 600;

export function fileSizeCheck() {
  const r = new Report("file-size");
  for (const f of files().filter((f) => /^(app|libs)\/.*\.blood$/.test(f))) {
    const lines = read(f).trimEnd().split("\n").length;
    if (lines > MOST) r.error(`${f} has ${lines} lines (max ${MOST}): split it`);
  }
  return r.finish();
}
