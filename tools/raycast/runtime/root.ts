// One screen of an extension: its component tree, the actions its last render offered, and when
// it counts as finished. Blood Type asks for a view's data once and draws the answer, so a render
// waits (within limits) for the state updates that follow it.
import { Renderer } from "./react";
import * as host from "./host";
import { draw } from "./screens";
import { toView, type View } from "./view";

/** How long one `render` waits for data. What comes later reaches lists, grids and details by `onLoadMore`. */
const RENDER_MS = 4000;
/** How long an action may run before its answer goes back without it. The code itself runs on. */
const ACTION_MS = 10000;
/** How long `onLoadMore` waits for what a render left out. */
const MORE_MS = 60000;
/** How long `isLoading` alone holds a render: some extensions never clear it. */
const LOADING_MS = 2500;
const MOST_RENDERS = 60;

const text = (v: any): string => JSON.stringify(v === undefined ? null : v);

/** Runs extension code in a session. `wait` returns once its condition holds or its time is up. */
export async function run(handler: () => any, wait: (done: () => boolean) => Promise<void>): Promise<host.Nav | null> {
  const session = host.begin();
  let failure: { e: any } | null = null;
  let over = false;
  const finish = (e: { e: any } | null) => {
    over = true;
    if (e && session.done) host.warn("Failed after the launcher had moved on: " + host.describe(e.e));
    failure = e;
    host.changed();
  };
  Promise.resolve().then(handler).then(() => finish(null), (e) => finish({ e }));
  await wait(() => over || session.nav !== null);
  host.end(session);
  if (failure) throw (failure as { e: any }).e;
  return session.nav;
}

export class Root {
  key: string;
  element: any;
  command: string;
  renderer: Renderer;
  parent: Root | null;
  onPop: (() => void) | null;
  view: View | null = null;
  sent = "";
  /** The host will render this screen again, and it's the same visit. */
  expected = false;
  /** The last answer left while something was still out. */
  late = false;
  searched = "";
  picked: string | null = null;
  announced: string | null = null;
  /** A form's fields by id: what they hold, the `value` last sent, and how often each was reset. */
  typed: Record<string, any> = {};
  given: Record<string, any> = {};
  resets: Record<string, number> = {};

  constructor(key: string, element: any, command: string, parent: Root | null, onPop: (() => void) | null) {
    this.key = key;
    this.element = element;
    this.command = command;
    this.parent = parent;
    this.onPop = onPop;
    this.renderer = new Renderer(host.changed);
  }

  draw(): void {
    this.view = toView(draw(this, () => this.renderer.expand(this.element)), this);
    // Raycast tells a dropdown's `onChange` its first value too.
    const dropdown = this.view.dropdown;
    if (dropdown && this.announced === null) {
      this.announced = dropdown.first;
      if (dropdown.onChange && dropdown.first !== null) dropdown.onChange(dropdown.first);
    }
  }

  pick(value: string): void {
    if (this.announced === value) return;
    this.announced = value;
    const dropdown = this.view && this.view.dropdown;
    if (dropdown && dropdown.onChange) dropdown.onChange(value);
    this.renderer.touch();
  }

  search(query: string): void {
    if (this.searched === query) return;
    this.searched = query;
    if (!this.view || !this.view.data.searchable) return;
    if (this.view.onSearch) this.view.onSearch(query);
    this.renderer.touch();
  }

  /** Renders until nothing changes and nothing is out, `done` says so, or `ms` pass. */
  async settle(ms: number, done: () => boolean): Promise<void> {
    let end = Date.now() + ms;
    let timer: any = null;
    let quiet = 0;
    let renders = 0;
    try {
      for (;;) {
        if (this.renderer.dirty) {
          if (++renders > MOST_RENDERS) throw new Error("Too many re-renders: does a component set state every time it renders?");
          this.draw();
          quiet = 0;
          continue;
        }
        // Promise chains take a few turns to reach the next state update.
        if (quiet < 25) {
          await host.pace.turn(quiet++);
          continue;
        }
        if (done()) return;
        if (host.isAsking()) end = Date.now() + ms;
        const left = end - Date.now();
        if (left <= 0) return;
        const change = host.nextChange();
        clearRaw(timer);
        timer = setRaw(host.changed, host.pace.loading ? Math.min(left, 250) : left);
        await change;
        quiet = 0;
      }
    } finally { clearRaw(timer); }
  }

  /** What `render`, `onSearch` and `onLoadMore` answer: after `ms` at most, or once `done`. */
  async answer(ms = RENDER_MS, done = () => false, loadingMs = LOADING_MS): Promise<any> {
    const start = Date.now();
    const loading = () => host.pace.loading && (this.view as View).loading;
    await this.settle(ms, () => (host.pending() === 0 && !(loading() && Date.now() - start < loadingMs)) || done());
    // An `isLoading` still set after `more` has waited this long is one that never clears.
    this.late = host.pending() > 0 || (loading() && Date.now() - start < MORE_MS);
    const data = Object.assign({}, (this.view as View).data);
    if (data.kind === "form") data.fields = data.fields.map((f: any) => this.field(f));
    this.sent = this.fingerprint();
    // Blood Type asks for the next page as soon as the pick is near the end, and an empty list
    // is always there: that is how rows that took too long still arrive.
    if (this.late && data.kind !== "form") data.pagination = { hasMore: true, pageSize: 2 };
    return data;
  }

  /** What arrives after `answer` gave up waiting. */
  more(): Promise<any> { return this.answer(MORE_MS, () => this.fingerprint() !== this.sent, MORE_MS); }

  /**
   * A form field as it goes to Blood Type, which keeps what the user typed unless `value` differs
   * from the one it was last given. So putting a field back to that same value (a form's reset)
   * needs a new id to be seen.
   */
  field(f: any): any {
    if (!this.controlled(f.id) && this.edited(f.id)) return Object.assign({}, f, { value: this.given[f.id] });
    if (f.value !== undefined) {
      if (f.id in this.typed && text(this.typed[f.id]) !== text(f.value) && text(this.given[f.id]) === text(f.value)) this.resets[f.id] = (this.resets[f.id] || 0) + 1;
      this.typed[f.id] = f.value;
    }
    this.given[f.id] = f.value;
    const n = this.resets[f.id];
    return n ? Object.assign({}, f, { id: f.id + "~" + n }) : f;
  }
  controlled(id: string): boolean {
    const field = (this.view as View).fields.get(id);
    return !!field && field.controlled;
  }
  /** The user changed the field since it was last given a value. */
  edited(id: string): boolean { return id in this.typed && text(this.typed[id]) !== text(this.given[id]); }

  /** The values of a form by the ids its author gave. */
  values(raw: any): Record<string, any> {
    const out: Record<string, any> = {};
    for (const id of Object.keys(raw || {})) out[this.fieldId(id)] = raw[id];
    return out;
  }
  fieldId(id: string): string {
    const cut = id.replace(/~\d+$/, "");
    return cut in this.resets ? cut : id;
  }

  /** The view as text. A field that already holds its `value`, or keeps what the user typed over a `defaultValue`, counts as unchanged. */
  fingerprint(): string {
    const data = (this.view as View).data;
    if (data.kind !== "form") return JSON.stringify(data);
    const holds = (f: any) => (f.id in this.typed && text(this.typed[f.id]) === text(f.value)) || (!this.controlled(f.id) && this.edited(f.id));
    const fields = data.fields.map((f: any) => (holds(f) ? Object.assign({}, f, { value: undefined }) : f));
    return JSON.stringify(Object.assign({}, data, { fields }));
  }

  /** Runs a handler, and answers where to go once it is over, asks to go somewhere, or takes too long. */
  async act(handler: () => any): Promise<any> {
    const outcome = await run(handler, (done) => this.settle(ACTION_MS, done));
    if (!outcome) return this.changes();
    if (outcome.push) this.expected = true;
    return outcome;
  }

  /** `{ reload: true }` when the view differs from the one on screen. */
  changes(): any {
    if (this.fingerprint() === this.sent) return undefined;
    this.expected = true;
    return { reload: true };
  }

  close(): void {
    this.renderer.unmount();
    if (this.onPop) this.onPop();
  }
}

declare const __rcTimers: any;
function setRaw(fn: () => void, ms: number): any { return __rcTimers.set(fn, ms); }
function clearRaw(id: any): void { if (id !== null) __rcTimers.clear(id); }
