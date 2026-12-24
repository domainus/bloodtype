// The global `process`. The environment's variables aren't visible to a plugin.
import * as os from "./os";
import { warn } from "../host";

export const process: any = {
  env: {}, argv: [], pid: 0, version: "v22.0.0", versions: { node: "22.0.0" },
  get platform(): string { return os.platform(); },
  get arch(): string { return os.arch(); },
  cwd: () => "/",
  nextTick: (fn: (...args: any[]) => void, ...args: any[]) => { Promise.resolve().then(() => fn(...args)); },
  uptime: () => 0,
  on: () => process, once: () => process, off: () => process,
  exit: () => { throw new Error("process.exit isn't available in Blood Type"); },
  stdout: { write: () => true }, stderr: { write: (text: string) => { warn(String(text)); return true; } },
};
export default process;
