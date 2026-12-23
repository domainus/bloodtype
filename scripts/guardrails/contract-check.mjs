// The files generated from the plugin contract and the command table match their sources.
import { spawnSync } from "node:child_process";
import { ROOT, Report } from "./lib.mjs";

export function contractCheck() {
  const r = new Report("contract-check (plugin types, API and CLI docs)");
  const run = spawnSync("python3", ["scripts/gen-contract.py", "--check"], { cwd: ROOT, encoding: "utf8" });
  if (run.status !== 0) r.error((run.stderr || run.error?.message || "gen-contract.py --check failed").trim());
  return r.finish();
}
