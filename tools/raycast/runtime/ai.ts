// `AI` over Quick AI, which picks the model and answers whole.
import * as host from "./host";

async function answer(prompt: string, signal: any): Promise<string> {
  if (signal && signal.aborted) throw signal.reason;
  const said = host.ask("BloodType", "Run", "ai.ask", { prompt }).then((r: any) => r.text);
  if (!signal) return said;
  return Promise.race([said, new Promise<string>((_, reject) => { signal.addEventListener("abort", () => reject(signal.reason)); })]);
}

export const AI = {
  Creativity: { None: "none", Low: "low", Medium: "medium", High: "high", Maximum: "maximum" },
  /** Empty: whichever model an extension names, Quick AI uses its own. */
  Model: {} as Record<string, string>,
  /** The answer's `data` event comes once, with all of it: Quick AI has nothing to stream to a plugin. */
  ask(prompt: string, options?: any): any {
    const said = answer(String(prompt), options && options.signal);
    const on = (event: string, listener: (text: string) => void) => {
      if (event === "data") said.then(listener, () => {});
      return out;
    };
    const out = { then: (ok: any, no: any) => said.then(ok, no), catch: (no: any) => said.catch(no), finally: (fn: any) => said.finally(fn), on };
    return out;
  },
  async refreshModels(): Promise<void> {},
};
