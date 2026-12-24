// The part of React a Raycast extension uses, without a DOM or a scheduler. A `Root` (root.ts)
// expands an element into a plain tree of Raycast components; hook state lives in one fiber per
// component, keyed by where it stands in the tree, and lasts from one expansion to the next.
import { hold } from "./host";

export interface Element { $element: true; type: any; key: string | null; props: any }

/** A Raycast component (`List.Item`) once everything around it has been expanded. */
export interface Node { kind: string; key: string | null; path: string; props: any; children: Node[] }

/** `effects` are the hooks whose effects the current expansion has to run. */
interface Fiber { type: any; hooks: any[]; effects: any[]; seen: number; scope: Map<any, any>; root: Renderer }

export const Fragment = "$fragment";

export function createElement(type: any, props?: any, ...children: any[]): Element {
  const given: any = Object.assign({}, props);
  const key = given.key === undefined || given.key === null ? null : String(given.key);
  delete given.key;
  if (children.length === 1) given.children = children[0];
  else if (children.length > 1) given.children = children;
  return { $element: true, type, key, props: given };
}

/** The automatic JSX runtime's call: children are in `props`, and the key stands apart. */
export function jsx(type: any, props: any, key?: any): Element {
  return { $element: true, type, key: key === undefined || key === null ? null : String(key), props: props || {} };
}

export function isValidElement(v: any): v is Element { return !!v && v.$element === true; }
export function cloneElement(el: Element, props?: any, ...children: any[]): Element {
  const next = createElement(el.type, Object.assign({}, el.props, props), ...children);
  if (next.key === null) next.key = el.key;
  return next;
}

/** Declares a Raycast component. It's called only by mistake: `expand` reads `$kind`. */
export function component(kind: string, statics?: any): any {
  const c: any = function () { throw new Error("<" + kind + "> must be used as JSX"); };
  c.$kind = kind;
  return Object.assign(c, statics);
}

function flat(children: any, into: any[] = []): any[] {
  if (Array.isArray(children)) for (const c of children) flat(c, into);
  else into.push(children);
  return into;
}

export const Children = {
  toArray: (children: any) => flat(children).filter((c) => c !== null && c !== undefined && typeof c !== "boolean"),
  map: (children: any, fn: (c: any, i: number) => any) => Children.toArray(children).map(fn),
  forEach: (children: any, fn: (c: any, i: number) => void) => Children.toArray(children).forEach(fn),
  count: (children: any) => Children.toArray(children).length,
  only: (child: any) => child,
};

// ---- expanding

let fiber: Fiber | null = null;
let slot = 0;

const same = (a: any[] | undefined, b: any[] | undefined): boolean =>
  !!a && !!b && a.length === b.length && a.every((v, i) => Object.is(v, b[i]));

export class Renderer {
  fibers = new Map<string, Fiber>();
  effects: any[] = [];
  round = 0;
  dirty = true;
  alive = true;
  /** Promises that components wait for. */
  waiting = new Set<any>();
  onDirty: () => void;
  constructor(onDirty: () => void) { this.onDirty = onDirty; }

  touch(): void {
    if (!this.alive) return;
    this.dirty = true;
    this.onDirty();
  }

  /** Runs every component once, then the effects whose dependencies changed. */
  expand(element: any): Node[] {
    this.round++;
    this.dirty = false;
    this.effects = [];
    const tree = this.attempt(() => this.nodes(element, "", new Map()), "", (e) => this.awaits(e) ? [] : null);
    for (const [path, f] of Array.from(this.fibers)) {
      if (f.seen === this.round) continue;
      this.fibers.delete(path);
      cleanUp(f);
    }
    const effects = this.effects;
    this.effects = [];
    for (const h of effects) if (typeof h.cleanup === "function") h.cleanup();
    for (const h of effects) h.cleanup = h.run();
    return tree;
  }

  /**
   * Runs `make`. When that throws and `rescue` has an answer, no effect of the part that failed
   * runs, and its components keep their state for the next try.
   */
  attempt(make: () => Node[], path: string, rescue: (e: any) => Node[] | null): Node[] {
    const before = this.effects.length;
    try { return make(); } catch (e) {
      this.effects.splice(before);
      for (const [at, f] of Array.from(this.fibers)) {
        if (!at.startsWith(path)) continue;
        if (f.seen === this.round) for (const h of f.effects) h.deps = undefined;
        f.seen = this.round;
      }
      const instead = rescue(e);
      if (instead === null) throw e;
      return instead;
    }
  }

  /** A component threw a promise, as `use` and `lazy` do: renders again once that is settled. */
  awaits(thrown: any): boolean {
    if (!thrown || typeof thrown.then !== "function") return false;
    if (this.waiting.has(thrown)) return true;
    this.waiting.add(thrown);
    const release = hold();
    const wake = () => {
      this.waiting.delete(thrown);
      this.touch();
      release();
    };
    thrown.then(wake, wake);
    return true;
  }

  unmount(): void {
    this.alive = false;
    for (const f of Array.from(this.fibers.values())) cleanUp(f);
    this.fibers.clear();
  }

  nodes(what: any, path: string, scope: Map<any, any>): Node[] {
    if (what === null || what === undefined || typeof what === "boolean" || typeof what === "string" || typeof what === "number") return [];
    if (Array.isArray(what)) {
      const out: Node[] = [];
      what.forEach((child, i) => {
        const at = isValidElement(child) && child.key !== null ? "k:" + child.key : String(i);
        for (const n of this.nodes(child, path + "/" + at, scope)) out.push(n);
      });
      return out;
    }
    if (!isValidElement(what)) throw new Error("Objects aren't valid as a React child: " + JSON.stringify(what));
    const { type, props } = what;
    if (type === Fragment) return this.nodes(props.children, path + "/f", scope);
    if (type === Suspense) {
      return this.attempt(() => this.nodes(props.children, path + "/s", scope), path + "/s/", (e) => this.awaits(e) ? this.nodes(props.fallback, path + "/w", scope) : null);
    }
    if (type && type.$provider) {
      const inner = new Map(scope);
      inner.set(type.$provider, props.value);
      return this.nodes(props.children, path + "/p", inner);
    }
    if (type && type.$consumer) {
      const ctx = type.$consumer;
      return this.nodes(props.children(scope.has(ctx.$provider) ? scope.get(ctx.$provider) : ctx.initial), path + "/c", scope);
    }
    if (type && type.$kind) return [this.host(what, path + "/" + type.$kind, scope)];
    if (typeof type !== "function") throw new Error("Unknown element type `" + String(type) + "`: HTML elements don't exist in Raycast views");
    // A new key starts a component afresh, as in React.
    const at = path + "/" + (type.name || "component") + (what.key === null ? "" : "#" + what.key);
    const body = isClass(type) ? (given: any) => classBody(type, given) : type;
    const { made, effects } = this.run(type, body, props, at, scope);
    const out = isClass(type)
      ? this.attempt(() => this.nodes(made, at, scope), at + "/", (e) => this.caught(e, what, at, path, scope))
      : this.nodes(made, at, scope);
    // After the children's, as in React: a parent's effect finds its children set up.
    // An error boundary that ran twice has pushed some already.
    for (const h of effects) if (!this.effects.includes(h)) this.effects.push(h);
    return out;
  }

  /** What an error boundary shows for an error below it, or null when it is none. */
  caught(e: any, what: Element, at: string, path: string, scope: Map<any, any>): Node[] | null {
    const self = (this.fibers.get(at) as Fiber).hooks[0].self;
    const derive = what.type.getDerivedStateFromError;
    if ((e && typeof e.then === "function") || self.$failed === this.round || !(derive || self.componentDidCatch)) return null;
    self.$failed = this.round; // Its fallback failing is for the boundary above.
    if (derive) self.setState(derive(e));
    if (self.componentDidCatch) self.componentDidCatch(e, { componentStack: "" });
    return this.nodes(what, path, scope);
  }

  /** A Raycast component's element props (`actions`, `detail`) are expanded like children. */
  host(el: Element, path: string, scope: Map<any, any>): Node {
    const props: any = {};
    for (const name of Object.keys(el.props)) {
      if (name === "children") continue;
      const value = el.props[name];
      // A pushed view stays an element until it is pushed.
      if (name === "target" || !isValidElement(value)) props[name] = value;
      else props[name] = this.nodes(value, path + "." + name, scope)[0];
    }
    return { kind: el.type.$kind, key: el.key, path, props, children: this.nodes(el.props.children, path, scope) };
  }

  run(type: any, body: any, props: any, path: string, scope: Map<any, any>): { made: any; effects: any[] } {
    let f = this.fibers.get(path);
    if (f && f.type !== type) {
      cleanUp(f);
      f = undefined;
    }
    if (!f) {
      f = { type, hooks: [], effects: [], seen: 0, scope, root: this };
      this.fibers.set(path, f);
    }
    f.seen = this.round;
    f.scope = scope;
    f.effects = [];
    const outer = fiber, outerSlot = slot;
    fiber = f;
    slot = 0;
    try { return { made: body(props), effects: f.effects }; } finally { fiber = outer; slot = outerSlot; }
  }
}

function cleanUp(f: Fiber): void {
  for (const h of f.hooks) if (h && typeof h.cleanup === "function") h.cleanup();
}

// ---- hooks

function hook(make: () => any): any {
  if (!fiber) throw new Error("A React hook was called outside of a component");
  const at = slot++;
  if (at === fiber.hooks.length) fiber.hooks.push(make());
  return fiber.hooks[at];
}

export function useReducer(reducer: any, initial: any, init?: any): [any, any] {
  const f = fiber as Fiber;
  const h = hook(() => {
    const made: any = { value: init ? init(initial) : initial, reducer };
    made.dispatch = (action: any) => {
      const next = made.reducer(made.value, action);
      if (Object.is(next, made.value)) return;
      made.value = next;
      f.root.touch();
    };
    return made;
  });
  h.reducer = reducer;
  return [h.value, h.dispatch];
}
const basic = (state: any, action: any) => (typeof action === "function" ? action(state) : action);
export function useState(initial?: any): [any, any] {
  return useReducer(basic, initial, (v: any) => (typeof v === "function" ? v() : v));
}
export function useRef(initial?: any): { current: any } { return hook(() => ({ current: initial })); }
export function useMemo(make: () => any, deps?: any[]): any {
  const h = hook(() => ({ value: undefined, deps: undefined }));
  if (!same(h.deps, deps)) {
    h.value = make();
    h.deps = deps;
  }
  return h.value;
}
export function useCallback(fn: any, deps?: any[]): any { return useMemo(() => fn, deps); }
export function useEffect(run: () => any, deps?: any[]): void {
  const h = hook(() => ({ run, deps: undefined, cleanup: undefined }));
  if (same(h.deps, deps)) return;
  h.run = run;
  h.deps = deps;
  (fiber as Fiber).effects.push(h);
}
export const useLayoutEffect = useEffect;
export const useInsertionEffect = useEffect;
export function useImperativeHandle(ref: any, make: () => any, deps?: any[]): void { useEffect(() => { if (ref) ref.current = make(); }, deps); }
let ids = 0;
export function useId(): string { return hook(() => ({ id: "r" + ++ids })).id; }
export function useDebugValue(): void {}
export function useDeferredValue(v: any): any { return v; }
export function useTransition(): [boolean, (fn: () => void) => void] { return [false, startTransition]; }
export function startTransition(fn: () => void): void { fn(); }
export function useSyncExternalStore(subscribe: (wake: () => void) => () => void, snapshot: () => any): any {
  const [, wake] = useReducer((n: number) => n + 1, 0);
  useEffect(() => subscribe(wake as any), [subscribe]);
  return snapshot();
}

let contexts = 0;
/** Psychoscript refuses an object that holds itself, so a context is known by its number. It is its own provider too, as in React 19. */
export function createContext(initial: any): any {
  const ctx = { $provider: "context-" + ++contexts, initial };
  return Object.assign({}, ctx, { Provider: { $provider: ctx.$provider }, Consumer: { $consumer: ctx } });
}
export function useContext(ctx: any): any {
  if (!fiber) throw new Error("useContext was called outside of a component");
  return fiber.scope.has(ctx.$provider) ? fiber.scope.get(ctx.$provider) : ctx.initial;
}

export function memo(type: any): any { return type; }
export function forwardRef(render: any): any { return (props: any) => render(props, props.ref || null); }
export function StrictMode(props: any): any { return props.children; }
/** What it shows while `use` or `lazy` below it waits is `fallback`. */
export function Suspense(props: any): any { return props.children; }

// ---- promises

const settled = new WeakMap<any, { value?: any; error?: any; failed: boolean }>();
/** Reads a context or a promise. A promise that is still out is thrown, for `Suspense`. */
export function use(source: any): any {
  // Psychoscript refuses to look for anything else on a promise.
  if (typeof source.then !== "function") return useContext(source);
  const done = settled.get(source);
  if (!done) {
    source.then((value: any) => settled.set(source, { value, failed: false }), (error: any) => settled.set(source, { error, failed: true }));
    throw source;
  }
  if (done.failed) throw done.error;
  return done.value;
}
export function lazy(load: () => Promise<any>): any {
  let module: any = null;
  return function Lazy(props: any) {
    if (!module) module = load();
    return createElement(use(module).default, props);
  };
}
/** Calls through, as React's own does outside of a server. */
export function cache(fn: any): any { return (...args: any[]) => fn(...args); }

// ---- class components

export class Component {
  static $class = true;
  props: any;
  state: any;
  context: any = undefined;
  refs: any = {};
  $queue: any[] = [];
  $failed = 0;
  $touch: () => void = () => {};
  constructor(props?: any) { this.props = props; }
  setState(change: any, then?: () => void): void {
    this.$queue.push({ change, then });
    this.$touch();
  }
  forceUpdate(then?: () => void): void { this.setState(null, then); }
  render(): any { return null; }
}
/** Every render draws the whole tree, so there is nothing for it to skip. */
export class PureComponent extends Component {}

const isClass = (type: any): boolean => type.$class === true;

/** A class component's turn as a function one: its instance is a hook, its lifecycle effects. */
function classBody(type: any, given: any): any {
  const props = Object.assign({}, type.defaultProps, given);
  const { ref } = props;
  delete props.ref;
  const root = (fiber as Fiber).root;
  const h = hook(() => ({ self: new type(props), mounted: false }));
  const self = h.self;
  const context = type.contextType ? useContext(type.contextType) : undefined;
  const before = { props: self.props, state: self.state };
  self.$touch = () => root.touch();
  self.props = props;
  self.context = context;
  const queue = self.$queue;
  self.$queue = [];
  for (const { change } of queue) self.state = Object.assign({}, self.state, typeof change === "function" ? change.call(self, self.state, props) : change);
  if (type.getDerivedStateFromProps) self.state = Object.assign({}, self.state, type.getDerivedStateFromProps(props, self.state || {}));
  const made = self.render();
  useEffect(() => {
    if (h.mounted && self.componentDidUpdate) self.componentDidUpdate(before.props, before.state);
    for (const { then } of queue) if (then) then.call(self);
  });
  useEffect(() => {
    h.mounted = true;
    if (typeof ref === "function") ref(self);
    else if (ref) ref.current = self;
    if (self.componentDidMount) self.componentDidMount();
    return () => {
      if (typeof ref === "function") ref(null);
      else if (ref) ref.current = null;
      if (self.componentWillUnmount) self.componentWillUnmount();
    };
  }, []);
  return made;
}

export function createRef(): { current: any } { return { current: null }; }

export default {
  Fragment, Children, Component, PureComponent, createElement, cloneElement, isValidElement, createContext, createRef, memo, forwardRef, Suspense, StrictMode, startTransition, use, lazy, cache,
  useState, useReducer, useRef, useMemo, useCallback, useEffect, useLayoutEffect, useInsertionEffect, useImperativeHandle, useId, useDebugValue,
  useDeferredValue, useTransition, useSyncExternalStore, useContext,
};
