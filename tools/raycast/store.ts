#!/usr/bin/env bun
// The Raycast Store plugin's helper. Prints one line of JSON: {"ok":true,…} or {"ok":false,"unfit","error","reasons"}.
//   bun store.ts prepare extensions/NAME COMMIT OUT_DIR
//   bun store.ts install FROM_DIR PLUGINS_DIR
import { install, prepare, StoreError, UNFIT } from "./src/store";

const [command, a, b, c] = process.argv.slice(2);
try {
  if (command === "prepare" && a && b && c) console.log(JSON.stringify({ ok: true, ...await prepare({ path: a, commit: b }, c) }));
  else if (command === "install" && a && b) console.log(JSON.stringify({ ok: true, ...await install(a, b) }));
  else { console.error("usage: store.ts prepare extensions/NAME COMMIT OUT_DIR | store.ts install FROM_DIR PLUGINS_DIR"); process.exit(2); }
} catch (e: any) {
  console.log(JSON.stringify({ ok: false, unfit: e.message === UNFIT, error: e instanceof StoreError ? e.message : "The install failed", reasons: e instanceof StoreError ? e.reasons : [String(e && e.message || e)] }));
  process.exit(1);
}
