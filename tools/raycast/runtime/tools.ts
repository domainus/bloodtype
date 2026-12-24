// An extension's AI tools: `src/tools/<name>`, whose default export does the work and whose
// `confirmation` says what to ask the user first.
import * as host from "./host";

const INFO = (v: any) => (Array.isArray(v) ? v : []).filter((i) => i && i.value !== undefined && i.value !== null).map((i) => ({ name: String(i.name), value: String(i.value) }));

/** `hook` is `run` or `confirm`. */
export async function tool(module: () => Promise<any>, name: string, hook: string, input: any): Promise<any> {
  host.enter("tools/" + name);
  const made = await module();
  if (hook === "run") return (await made.main(input)) ?? null;
  const ask = made.all && (made.all.confirmation || (made.all.default && made.all.default.confirmation));
  const said = typeof ask === "function" ? await ask(input) : undefined;
  if (!said) return undefined;
  return { message: said.message ? String(said.message) : undefined, info: INFO(said.info), destructive: said.style === "destructive" };
}
