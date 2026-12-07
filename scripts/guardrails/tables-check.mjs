// Generated files match their sources: `cargo run -p rycast-plugin-spec -- --check`.
// RYCAST_GUARDRAILS_NO_CARGO=1 skips it (and says so) on a machine that must not compile. CI never sets it.
import { spawnSync } from "node:child_process";
import { ROOT, Report } from "./lib.mjs";

export function tablesCheck() {
  const r = new Report("tables-check (plugin contract codegen)");
  if (process.env.RYCAST_GUARDRAILS_NO_CARGO === "1") {
    console.log("skip tables-check: RYCAST_GUARDRAILS_NO_CARGO=1");
    return true;
  }
  const run = spawnSync("cargo", ["run", "-q", "-p", "rycast-plugin-spec", "--", "--check"], { cwd: ROOT, encoding: "utf8" });
  if (run.status !== 0) r.error((run.stderr || run.stdout || "rycast-plugin-spec --check failed").trim());
  return r.finish();
}
