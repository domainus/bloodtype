// Which screens of the extension are open. Blood Type calls one hidden view for every pushed
// screen and tells them apart by `props`; it doesn't say when a screen closed, so that is worked
// out from what it renders next.
import { Root } from "./root";
import { createElement } from "./react";
import * as host from "./host";
import { PUSHED } from "./register";

export { PUSHED };

/** The screen whose components are running. */
export let drawing: Root | null = null;
export function draw<T>(root: Root, expand: () => T): T {
  const outer = drawing;
  drawing = root;
  try { return expand(); } finally { drawing = outer; }
}

const roots = new Map<string, Root>();
/** Elements an action offers to push, by the id in its `props`. */
const targets = new Map<string, { element: any; parent: Root; onPop: (() => void) | null }>();
let next = 1;
/** Ids of a process that started anew mustn't be those of screens still open from the one before. */
export function countFrom(n: number): void { next = n; }

/** A `Nav` that opens `element` over `parent`. */
export function push(element: any, parent: Root | null, onPop?: () => void): host.Nav {
  const id = "push:" + next++;
  if (parent) targets.set(id, { element, parent, onPop: onPop || null });
  return { push: PUSHED, props: { __raycastPushId: id } };
}

/** The same for an action Blood Type runs by itself, which needs one id for all renders. */
export function offer(name: string, element: any, parent: Root, onPop?: () => void): any {
  const id = "push:" + parent.key + ":" + name;
  targets.set(id, { element, parent, onPop: onPop || null });
  return { __raycastPushId: id };
}

function drop(root: Root): void {
  for (const child of Array.from(roots.values())) if (child.parent === root) drop(child);
  roots.delete(root.key);
  for (const [id, t] of Array.from(targets)) if (t.parent === root) targets.delete(id);
  root.close();
}

/** The screen a hook's `props` mean, without opening it. */
export function find(command: string, props: any): Root | undefined {
  return roots.get(keyOf(command, props));
}

function keyOf(command: string, props: any): string {
  if (props && props.__raycastPushId) return props.__raycastPushId;
  return props && props.__raycastLaunch ? "launch:" + props.__raycastLaunch : "view:" + command;
}

/** A launch of a view command that a command with arguments hands to its view. */
export function launch(props: any): any { return Object.assign({ __raycastLaunch: next++ }, props); }

/** The screen to render: the one that is open, or a fresh one. `load` gives the command's component. */
export async function open(command: string, props: any, query: string, filter: string | null, load: () => Promise<any>): Promise<Root | null> {
  const key = keyOf(command, props);
  let root = roots.get(key);
  // The one view of a command keeps its id between visits. Blood Type renders it again after a
  // reload or a pop that began here, with a filter picked, or with text typed; anything else is
  // the user opening it anew.
  if (root && key.startsWith("view:") && !root.expected && !query && filter === null) {
    drop(root);
    root = undefined;
  }
  if (root) {
    root.expected = false;
    // This one shows again, so whatever was over it is gone.
    for (const child of Array.from(roots.values())) if (child.parent === root) drop(child);
    return root;
  }
  let made: Root;
  if (props && props.__raycastPushId) {
    const target = targets.get(key);
    if (!target) return null;
    target.parent.expected = true;
    made = new Root(key, target.element, target.parent.command, target.parent, target.onPop);
  } else {
    const component = await load();
    const given = props && props.__raycastLaunch ? props : { launchContext: props || undefined };
    made = new Root(key, createElement(component, {
      arguments: given.arguments || {}, launchType: "userInitiated", launchContext: given.launchContext, fallbackText: undefined, draftValues: undefined,
    }), command, null, null);
  }
  roots.set(key, made);
  return made;
}
