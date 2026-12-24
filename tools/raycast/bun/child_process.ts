// Node's own `child_process`, with renders waiting for the programs it starts.
import real from "node:child_process";
import { promisify } from "node:util";
import { hold } from "../runtime/host";

export const { ChildProcess, execFileSync, execSync, fork, spawnSync } = real;

function tracked<T extends (...args: any[]) => any>(start: T): T {
  const wrapped: any = (...args: any[]) => {
    const child = start(...args), release = hold();
    child.once("close", release);
    child.once("error", release);
    // A program meant to outlive its command is nothing to wait for.
    const unref = child.unref;
    child.unref = () => { release(); return unref.call(child); };
    return child;
  };
  const own = (start as any)[promisify.custom];
  if (own) wrapped[promisify.custom] = (...args: any[]) => {
    const release = hold(), ran = own(...args);
    ran.then(release, release);
    return ran;
  };
  return wrapped;
}

export const spawn = tracked(real.spawn as any) as typeof real.spawn;
export const exec = tracked(real.exec as any) as typeof real.exec;
export const execFile = tracked(real.execFile as any) as typeof real.execFile;
export default { ...real, spawn, exec, execFile };
