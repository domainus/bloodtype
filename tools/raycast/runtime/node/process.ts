// The global `process`. The environment's variables aren't visible to a plugin.
import * as os from "./os";
import { call, describe, warn } from "../host";

/**
 * Sends the signal with `kill`, which answers later than Node does: a failure is only logged, and
 * signal 0, which asks whether a program runs, can't be answered.
 */
function kill(pid: number, signal: string | number = "SIGTERM"): boolean {
  if (!Number.isInteger(pid)) throw new TypeError("process.kill needs a process id, not " + String(pid));
  if (signal === 0) throw new Error("process.kill(pid, 0) isn't available in Blood Type: run `ps -p` with child_process instead");
  call("Process", "Run", "/bin/kill", ["-" + String(signal).replace(/^SIG/, ""), "--", String(pid)], {})
    .then((ran) => { if (ran.status !== 0) warn("process.kill " + pid + ": " + ran.stderr.trim()); }, (e) => warn("process.kill " + pid + ": " + describe(e)));
  return true;
}

export const process: any = {
  env: {}, argv: [], pid: 0, version: "v22.0.0", versions: { node: "22.0.0" },
  get platform(): string { return os.platform(); },
  get arch(): string { return os.arch(); },
  cwd: () => "/",
  nextTick: (fn: (...args: any[]) => void, ...args: any[]) => { Promise.resolve().then(() => fn(...args)); },
  uptime: () => 0,
  kill,
  on: () => process, once: () => process, off: () => process,
  exit: () => { throw new Error("process.exit isn't available in Blood Type"); },
  stdout: { write: () => true }, stderr: { write: (text: string) => { warn(String(text)); return true; } },
};
const { env, argv, cwd, nextTick, exit } = process;
export { env, argv, cwd, nextTick, exit, kill };
export default process;
