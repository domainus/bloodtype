// The sandbox's end of the line to an extension's process. `Process.Open` starts the process and
// ends it with the plugin; each line is a message as JSON, either way:
//   to it:   { store, env }                       first
//            { hook, target, args, prefs, env }   call something of the extension
//            { answer, ok, value }                a service call's answer
//   from it: { got } then { done, ok, value }     that hook has arrived; what came of it
//            { call, service, method, args }      `call` is 0 when nobody waits for an answer
//            { warn } or { info }                 for the plugin's log

/** Blood Type's queues hold 256 calls, and one plugin that fills them stops the app. An extension may ask for a thing in every row of a list. */
const MOST_CALLS = 64;

interface Waiting { target: any; args: any[]; got: boolean; tries: number; resolve: (v: any) => void; reject: (e: any) => void }

export class Link {
  ctx: any;
  prefs: string[];
  /** The process: none, starting (null), or its id. */
  id: string | null | undefined = undefined;
  /** Messages for the process while it starts. */
  queue: any[] = [];
  waiting = new Map<number, Waiting>();
  next = 1;
  calls = 0;
  later: (() => Promise<any>)[] = [];

  constructor(ctx: any, prefs: string[]) {
    this.ctx = ctx;
    this.prefs = prefs;
  }

  /** Calls one of the extension's functions in its process, which is started if there is none. */
  hook(target: any, args: any[]): Promise<any> {
    return new Promise((resolve, reject) => {
      const n = this.next++;
      this.waiting.set(n, { target, args, got: false, tries: 0, resolve, reject });
      this.ask(n);
    });
  }

  ask(n: number): void {
    const { target, args } = this.waiting.get(n) as Waiting;
    const prefs: Record<string, any> = {};
    for (const id of this.prefs) prefs[id] = this.ctx.GetService("Preferences").Get(id);
    if (this.id === undefined) this.start();
    this.send({ hook: n, target, args, prefs, env: this.environment() });
  }

  environment(): any { return this.ctx.GetService("Environment").Get(); }

  start(): void {
    this.id = null;
    const store: Record<string, any> = {}, Store = this.ctx.GetService("Store"), env = this.environment();
    for (const key of Store.Keys()) store[key] = Store.Get(key);
    this.queue = [{ store, env }];
    this.ctx.GetService("Process").Open("bun", [env.pluginPath + "/raycast.bun/main.mjs"], { cwd: env.pluginPath }).then((id: string) => {
      this.id = id;
      for (const message of this.queue.splice(0)) this.send(message);
      this.listen(id);
    }, (e: any) => {
      this.id = undefined;
      const why = String((e && e.message) || e);
      this.fail(/not installed|not found/.test(why) ? "This extension runs with Bun, which isn't installed. Get it from bun.sh, then try again." : why);
    });
  }

  send(message: any): void {
    if (!this.id) this.queue.push(message);
    // When it has ended, `listen` hears so too.
    else {
      const id = this.id, line = JSON.stringify(message);
      this.soon(() => this.ctx.GetService("Process").Write(id, line).catch(() => {}));
    }
  }

  /** Makes a call to Blood Type in its turn. */
  soon(call: () => Promise<any>): void {
    this.later.push(call);
    this.turn();
  }
  turn(): void {
    while (this.later.length && this.calls < MOST_CALLS) {
      this.calls++;
      const over = () => { this.calls--; this.turn(); };
      (this.later.shift() as () => Promise<any>)().then(over, over);
    }
  }

  async listen(id: string): Promise<void> {
    const Process = this.ctx.GetService("Process");
    try {
      for (let lines = await Process.Read(id); lines !== null; lines = await Process.Read(id)) for (const line of lines) this.read(line);
    } catch (e: any) { this.ctx.GetService("Log").Warn("The extension's process can't be read: " + ((e && e.message) || e)); }
    this.ended(id);
  }

  read(line: string): void {
    // A program the extension starts may print between the messages.
    if (line.slice(0, 2) !== '{"') return;
    let message: any;
    try { message = JSON.parse(line); } catch (e) { return; }
    this.take(message);
  }

  take(m: any): void {
    if ("got" in m) {
      const w = this.waiting.get(m.got);
      if (w) w.got = true;
    } else if ("done" in m) {
      const w = this.waiting.get(m.done);
      this.waiting.delete(m.done);
      if (w) m.ok ? w.resolve(m.value) : w.reject(new Error(m.value));
    } else if ("call" in m) this.serve(m);
    else if ("warn" in m) this.ctx.GetService("Log").Warn(m.warn);
    else if ("info" in m) this.ctx.GetService("Log").Info(m.info);
  }

  /** Makes a service call for the process. */
  serve(m: any): void {
    const id = this.id;
    const tell = (ok: boolean, value: any) => { if (m.call && this.id === id) this.send({ answer: m.call, ok, value }); };
    const failed = (e: any) => tell(false, String((e && e.message) || e));
    const call = () => {
      try { return Promise.resolve(this.ctx.GetService(m.service)[m.method](...m.args)).then((v) => tell(true, v), failed); } catch (e) { failed(e); return Promise.resolve(); }
    };
    // A toast or a question lasts as long as the user leaves it.
    if (!m.call || m.service === "Toast" || m.service === "Alert") call();
    else this.soon(call);
  }

  /** It ends by itself when nobody needs it for a while. A hook it never saw goes to a new one. */
  ended(id: string): void {
    if (this.id !== id) return;
    this.id = undefined;
    this.queue = [];
    for (const [n, w] of Array.from(this.waiting)) {
      if (!w.got && w.tries++ < 1) { this.ask(n); continue; }
      this.waiting.delete(n);
      w.reject(new Error("The extension stopped before it answered. Its log (bloodtype plugins log " + this.ctx.id + ") may say why."));
    }
  }

  fail(why: string): void {
    const all = Array.from(this.waiting.values());
    this.waiting.clear();
    this.queue = [];
    for (const w of all) w.reject(new Error(why));
  }
}
