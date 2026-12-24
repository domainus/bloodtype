// `useSQL` and `executeSQL` of `@raycast/utils`, through the `sqlite3` program.
import { call, describe } from "./host";
import { component, createElement } from "./react";
import { usePromise } from "./utils";

async function run(program: string, args: string[]): Promise<string> {
  const r = await call("Process", "Run", program, args, { timeout: 60 });
  if (r.status !== 0) throw new Error((r.stderr || `${program} failed (${r.status})`).trim());
  return r.stdout;
}
const ask = (path: string, query: string): Promise<string> => run("sqlite3", ["-readonly", "-json", path, query]);

/** A copy, with the changes its owner hasn't merged yet, for a database another app holds locked. */
async function askCopy(path: string, query: string): Promise<string> {
  const dir = (await run("mktemp", ["-d"])).trim(), copy = dir + "/copy.db";
  try {
    await run("cp", [path, copy]);
    await run("cp", [path + "-wal", copy + "-wal"]).catch(() => ""); // Only some have one.
    // Reading a copy with a log needs to write beside it.
    return await run("sqlite3", ["-json", copy, query]);
  } finally { await run("rm", ["-rf", dir]); }
}

export async function executeSQL(databasePath: string, query: string): Promise<any[]> {
  let out: string;
  try { out = await ask(databasePath, query); } catch (e) {
    if (/not installed/.test(describe(e))) throw new Error("This needs the sqlite3 program. Install it (on Linux, the package is called sqlite or sqlite3) and try again.");
    if (!/database is (locked|busy)|\((5|6|14)\)|unable to open database file|readonly database/.test(describe(e))) throw e;
    out = await askCopy(databasePath, query);
  }
  return out.trim() ? JSON.parse(out) : [];
}

const DENIED = /authorization denied|operation not permitted/i;

export function useSQL(databasePath: string, query: string, options?: any): any {
  const { permissionPriming, onError, ...rest } = options || {};
  const state = usePromise(executeSQL, [databasePath, query], Object.assign(rest, onError ? { onError } : null));
  const denied = !!state.error && DENIED.test(describe(state.error));
  return Object.assign({}, state, { permissionView: denied ? createElement(Denied, { why: permissionPriming }) : null });
}

const Detail = component("Detail"), Panel = component("ActionPanel"), Open = component("Action.Open");
/** macOS keeps some apps' data from others until the user says otherwise. */
function Denied({ why }: any): any {
  return createElement(Detail, {
    markdown: `# Blood Type Needs Full Disk Access\n\n${why ? why + "\n\n" : ""}Turn on Blood Type in System Settings → Privacy & Security → Full Disk Access, then open this again.`,
    actions: createElement(Panel, null, createElement(Open, { title: "Open System Settings", target: "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles" })),
  });
}
