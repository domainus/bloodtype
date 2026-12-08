// Generated files match their sources: `cargo run -p rycast-plugin-spec -- --check` (plugin
// contract) and `cargo run -p rycast-control -- --check` (docs/cli.md, and every control command
// has a CLI spelling).
// RYCAST_GUARDRAILS_NO_CARGO=1 skips it (and says so) on a machine that must not compile. CI never sets it.
import { spawnSync } from "node:child_process";
import { ROOT, Report } from "./lib.mjs";

export function tablesCheck() {
  const r = new Report("tables-check (plugin contract and CLI codegen)");
  if (process.env.RYCAST_GUARDRAILS_NO_CARGO === "1") {
    console.log("skip tables-check: RYCAST_GUARDRAILS_NO_CARGO=1");
    return true;
  }
  for (const pkg of ["rycast-plugin-spec", "rycast-control"]) {
    const run = spawnSync("cargo", ["run", "-q", "-p", pkg, "--", "--check"], { cwd: ROOT, encoding: "utf8" });
    if (run.status !== 0) r.error((run.stderr || run.stdout || `${pkg} --check failed`).trim());
  }
  return r.finish();
}
