// `node:fs`, asynchronous only, by running the system's own small programs (which needs
// `process`). Paths are arguments, never part of a command's text. Contents are UTF-8 text.
import { call } from "../host";
import { ASSETS } from "../images";
import { homedir, platform } from "./os";

function real(path: any): string {
  const p = String(path && path.href ? decodeURIComponent(path.pathname) : path);
  if (p.startsWith(ASSETS)) throw new Error("fs: the extension's assets can't be read as files in Blood Type; import the data instead");
  return p === "~" || p.startsWith("~/") ? homedir() + p.slice(1) : p;
}

async function sh(what: string, script: string, args: string[], stdin?: string): Promise<string> {
  const ran = await call("Process", "Run", "/bin/sh", ["-c", script, "sh"].concat(args), stdin === undefined ? {} : { stdin });
  if (ran.status === 0) return ran.stdout;
  const said = String(ran.stderr || "").trim();
  const code = /no such file/i.test(said) || ran.status === 44 ? "ENOENT" : /permission denied/i.test(said) ? "EACCES" : /exists/i.test(said) ? "EEXIST" : "EIO";
  throw Object.assign(new Error(`${code}: ${said || "failed"}, ${what} '${args[0]}'`), { code, path: args[0], syscall: what });
}

class Entry {
  name: string;
  kind: string;
  constructor(name: string, kind: string) { this.name = name; this.kind = kind; }
  isDirectory(): boolean { return this.kind === "directory"; }
  isFile(): boolean { return this.kind === "file"; }
  isSymbolicLink(): boolean { return this.kind === "link"; }
}
class Stats extends Entry {
  size: number;
  mtimeMs: number;
  mtime: Date;
  constructor(line: string) {
    const [size, seconds, ...kind] = line.trim().split(" ");
    super("", /directory/i.test(kind.join(" ")) ? "directory" : /link/i.test(kind.join(" ")) ? "link" : "file");
    this.size = Number(size);
    this.mtimeMs = Number(seconds) * 1000;
    this.mtime = new Date(this.mtimeMs);
  }
}
const statWith = (flags: string) => async (path: any): Promise<Stats> => {
  const format = platform() === "linux" ? `stat ${flags} -c '%s %Y %F'` : `stat ${flags} -f '%z %m %HT'`;
  return new Stats(await sh("stat", `${format} -- "$1"`, [real(path)]));
};

export const promises = {
  async readFile(path: any, options?: any): Promise<any> {
    const text = await sh("open", 'cat -- "$1"', [real(path)]);
    return typeof options === "string" || (options && options.encoding) ? text : (Buffer as any).from(text);
  },
  async writeFile(path: any, data: any): Promise<void> { await sh("open", 'cat > "$1"', [real(path)], String(data)); },
  async appendFile(path: any, data: any): Promise<void> { await sh("open", 'cat >> "$1"', [real(path)], String(data)); },
  async readdir(path: any, options?: any): Promise<any[]> {
    const lines = (await sh("scandir", 'cd -- "$1" && ls -1Ap', [real(path)])).split("\n").filter(Boolean);
    const all = lines.map((l) => (l.endsWith("/") ? new Entry(l.slice(0, -1), "directory") : new Entry(l, "file")));
    return options && options.withFileTypes ? all : all.map((e) => e.name);
  },
  stat: statWith("-L"),
  lstat: statWith(""),
  async access(path: any): Promise<void> { await sh("access", 'test -e "$1" || exit 44', [real(path)]); },
  async mkdir(path: any, options?: any): Promise<void> { await sh("mkdir", options && options.recursive ? 'mkdir -p -- "$1"' : 'mkdir -- "$1"', [real(path)]); },
  async unlink(path: any): Promise<void> { await sh("unlink", 'rm -- "$1"', [real(path)]); },
  async rm(path: any, options?: any): Promise<void> {
    const o = options || {};
    await sh("rm", `rm ${o.recursive ? "-r " : ""}${o.force ? "-f " : ""}-- "$1"`, [real(path)]);
  },
  async rmdir(path: any): Promise<void> { await sh("rmdir", 'rmdir -- "$1"', [real(path)]); },
  async rename(from: any, to: any): Promise<void> { await sh("rename", 'mv -f -- "$1" "$2"', [real(from), real(to)]); },
  async copyFile(from: any, to: any): Promise<void> { await sh("copyfile", 'cp -- "$1" "$2"', [real(from), real(to)]); },
};

/** The callback form of the same functions. */
const back = (fn: (...args: any[]) => Promise<any>) => (...args: any[]) => {
  const done = args.pop();
  fn(...args).then((v) => done(null, v), (e) => done(e));
};
export const readFile = back(promises.readFile), writeFile = back(promises.writeFile), appendFile = back(promises.appendFile), readdir = back(promises.readdir);
export const stat = back(promises.stat), lstat = back(promises.lstat), access = back(promises.access), mkdir = back(promises.mkdir), unlink = back(promises.unlink);
export const rm = back(promises.rm), rmdir = back(promises.rmdir), rename = back(promises.rename), copyFile = back(promises.copyFile);
export const constants = { F_OK: 0, R_OK: 4, W_OK: 2, X_OK: 1 };

const never = (name: string): any => () => { throw new Error(`fs.${name} is not available synchronously in the Blood Type sandbox: use fs.promises`); };
export const existsSync = never("existsSync"), readFileSync = never("readFileSync"), writeFileSync = never("writeFileSync"), appendFileSync = never("appendFileSync");
export const readdirSync = never("readdirSync"), statSync = never("statSync"), lstatSync = never("lstatSync"), accessSync = never("accessSync"), mkdirSync = never("mkdirSync");
export const unlinkSync = never("unlinkSync"), rmSync = never("rmSync"), renameSync = never("renameSync"), copyFileSync = never("copyFileSync");
export const createReadStream = never("createReadStream"), createWriteStream = never("createWriteStream"), watch = never("watch");
export default {
  promises, constants, readFile, writeFile, appendFile, readdir, stat, lstat, access, mkdir, unlink, rm, rmdir, rename, copyFile, existsSync, readFileSync, writeFileSync,
  appendFileSync, readdirSync, statSync, lstatSync, accessSync, mkdirSync, unlinkSync, rmSync, renameSync, copyFileSync, createReadStream, createWriteStream, watch,
};
