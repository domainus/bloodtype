// `node:child_process` over Blood Type's Process service, which runs a program to its end and
// then answers: no streaming, and nothing synchronous.
import { call } from "../host";
import { EventEmitter } from "./events";
import { customPromisify } from "./util";

function start(program: string, args: string[], options: any): Promise<any> {
  const o = options || {};
  const env: Record<string, string> = {};
  for (const k of Object.keys(o.env || {})) if (o.env[k] !== undefined) env[k] = String(o.env[k]);
  return call("Process", "Run", program, args.map(String), {
    cwd: o.cwd ? String(o.cwd) : undefined, env, stdin: o.input === undefined ? undefined : String(o.input), timeout: o.timeout ? Math.min(600, Math.ceil(o.timeout / 1000)) : undefined,
  });
}

function failure(command: string, ran: any): any {
  return Object.assign(new Error("Command failed: " + command + (ran.stderr ? "\n" + ran.stderr : "")), { code: ran.status, stdout: ran.stdout, stderr: ran.stderr, cmd: command });
}

/** Resolves with the output, or rejects as Node does for a non-zero exit. */
async function output(program: string, args: string[], options: any, shown: string): Promise<{ stdout: string; stderr: string }> {
  const ran = await start(program, args, options);
  if (ran.status !== 0) throw failure(shown, ran);
  return { stdout: ran.stdout, stderr: ran.stderr };
}

function answer(ran: Promise<any>, done: any): Child {
  const child = new Child();
  child.follow(ran.then((r) => ({ status: 0, stdout: r.stdout, stderr: r.stderr }), (e) => {
    if (e.stdout === undefined) throw e;
    return { status: e.code, stdout: e.stdout, stderr: e.stderr };
  }), !!done);
  if (done) ran.then((r) => done(null, r.stdout, r.stderr), (e) => done(e, e.stdout || "", e.stderr || ""));
  return child;
}

export function execFile(file: string, ...rest: any[]): Child {
  const done = rest.find((r) => typeof r === "function");
  const args = Array.isArray(rest[0]) ? rest[0] : [];
  const options = rest.find((r) => r && typeof r === "object" && !Array.isArray(r));
  return answer(output(file, args, options, [file].concat(args).join(" ")), done);
}
export function exec(command: string, ...rest: any[]): Child {
  const done = rest.find((r) => typeof r === "function");
  return answer(output("/bin/sh", ["-c", command], rest.find((r) => r && typeof r === "object"), command), done);
}
(execFile as any)[customPromisify] = (file: string, args?: any, options?: any) =>
  output(file, Array.isArray(args) ? args : [], Array.isArray(args) ? options : args, file);
(exec as any)[customPromisify] = (command: string, options?: any) => output("/bin/sh", ["-c", command], options, command);

class Stream extends EventEmitter { setEncoding(): this { return this; } }

/** A program's events, all sent once it has ended. */
export class Child extends EventEmitter {
  stdout = new Stream();
  stderr = new Stream();
  stdin = { write: () => { throw new Error("child_process: a running program's stdin can't be written in Blood Type; pass `input` to exec or execFile"); }, end: () => {} };
  pid = 0;
  exitCode: number | null = null;
  kill(): boolean { return false; }
  follow(ran: Promise<any>, quiet: boolean): void {
    ran.then((r) => {
      this.exitCode = r.status;
      if (r.stdout) this.stdout.emit("data", r.stdout);
      if (r.stderr) this.stderr.emit("data", r.stderr);
      this.stdout.emit("end");
      this.stderr.emit("end");
      this.emit("exit", r.status, null);
      this.emit("close", r.status, null);
    }, (e) => { if (!this.emit("error", e) && !quiet) throw e; });
  }
}
export function spawn(program: string, args?: any, options?: any): Child {
  const list = Array.isArray(args) ? args : [];
  const o = (Array.isArray(args) ? options : args) || {};
  const child = new Child();
  child.follow(o.shell ? start("/bin/sh", ["-c", [program].concat(list).join(" ")], o) : start(program, list, o), false);
  return child;
}

const never = (name: string) => () => { throw new Error(`${name} is not available synchronously in the Blood Type sandbox: use exec, execFile or spawn`); };
export const execSync = never("execSync");
export const execFileSync = never("execFileSync");
export const spawnSync = never("spawnSync");
export default { exec, execFile, spawn, execSync, execFileSync, spawnSync };
