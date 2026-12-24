// Registers an extension's commands with Blood Type. build.ts writes the entry that calls
// `launch` with the manifest, reduced to `Config`, and a loader for each command's module.
import * as host from "./host";
import * as screens from "./screens";
import { Root, run } from "./root";
import { handlerKey } from "./actions";
import { register } from "./register";
import { createElement } from "./react";
import { toBar } from "./menubar";
import { tool } from "./tools";

type Loaders = Record<string, () => any>;

function entry(module: any, name: string): any {
  const made = module && module.default !== undefined ? module.default : module;
  const found = made && made.default !== undefined ? made.default : made;
  if (typeof found !== "function") throw new Error(`"${name}" has no default export to run`);
  return found;
}

/** Sees to preferences first, since a command's module may read them as it loads. */
async function load(loaders: Loaders, name: string): Promise<any> {
  await host.loadSecrets();
  const missing = host.missing();
  if (missing.length) throw new Error(`Set ${missing.join(", ")} in Settings → Extensions → ${host.config.title} first`);
  return entry(await loaders[name](), name);
}

const typeOf = (launchType: string): string => (launchType === "background" ? "background" : "userInitiated");

async function noView(loaders: Loaders, command: host.CommandConfig, given: any): Promise<any> {
  host.enter(command.name, typeOf(given.launchType));
  const main = await load(loaders, command.name);
  const props = { arguments: given.arguments || {}, launchType: host.launchType, launchContext: given.context };
  let toast: string | null = null;
  const nav = await run(async () => {
    const mine = host.session();
    await main(props);
    toast = mine && mine.toast;
  }, async (done) => { while (!done()) await host.nextChange(); });
  // The launcher closes when a command is over, and its toast with it.
  if (toast !== null && !host.closed) host.service("HUD").Show(toast);
  return nav || undefined;
}

/** What a widget's card and the menu bar show: components with no screen, by `widgets/<name>` or a command's name. */
const standing = new Map<string, Root>();
/** How long a card may load. Nobody waits on it. */
const CARD_MS = 15000;

/** Renders it anew, since its effects are what fetches. */
async function stand(loaders: Loaders, name: string): Promise<{ root: Root; data: any }> {
  host.enter(name, "background");
  const root = new Root("standing:" + name, createElement(await load(loaders, name), { launchType: "background", arguments: {} }), name, null, null);
  root.draw();
  const { pagination, ...data } = await root.answer(CARD_MS, () => false, CARD_MS);
  const old = standing.get(name);
  standing.set(name, root);
  if (old) old.close();
  return { root, data };
}

/** A widget that draws none of the templates leaves its heading. */
const card = (data: any): any => (data.kind ? null : data);

/** Runs `action` of what stands there. A process that started anew has to draw it first. */
async function pressed(loaders: Loaders, name: string, item: string | null, action: string): Promise<any> {
  const root = standing.get(name) || (await stand(loaders, name)).root;
  host.enter(name);
  const handler = (root.view as any).handlers.get(handlerKey(item, action));
  if (!handler) throw new Error("That isn't there any more");
  const nav = await root.act(() => handler());
  return nav && nav.reload ? undefined : nav;
}

/** Puts a menu-bar command in the menu bar, or takes it away, as its setting says. */
async function menuBar(loaders: Loaders, command: host.CommandConfig): Promise<void> {
  if (host.service("Preferences").Get(`menubar.${command.name}`) !== true) {
    const old = standing.get(command.name);
    standing.delete(command.name);
    if (old) old.close();
    await host.call("MenuBar", "Hide", command.name);
    return;
  }
  const { data } = await stand(loaders, command.name);
  await host.call("MenuBar", "Show", toBar(command.name, command.title, data, command.icon));
}

/** The hooks of a view: a command's own, or the one every pushed screen shares. */
function hooks(command: string | null, loaders: Loaders): any {
  const enter = (root: Root | undefined, props: any): string => {
    const name = command || (root ? root.command : "");
    host.enter(name, props && props.launchType);
    return name;
  };
  /** `lost` answers when the screen is gone: outside the sandbox the process may have started anew under an open view. */
  const on = async (props: any, act: (root: Root) => any, lost?: () => any): Promise<any> => {
    const root = screens.find(command || "", props);
    enter(root, props);
    return root && root.view ? act(root) : lost && lost();
  };
  const again = () => ({ reload: true });
  const all = {
    async render(props: any, query: string, filter: string | null) {
      enter(screens.find(command || "", props), props);
      const root = await screens.open(command || "", props, query, filter, () => load(loaders, command as string));
      if (!root) return { kind: "detail", markdown: "This screen is no longer open. Go back and open it again." };
      host.enter(root.command, props && props.launchType);
      if (!root.view) root.draw();
      if (filter !== null && filter !== undefined) root.pick(filter);
      root.search(query || "");
      return root.answer();
    },
    onSearch: (query: string, props: any, filter: string | null) => on(props, (root) => {
      if (filter !== null && filter !== undefined) root.pick(filter);
      root.search(query);
      return root.answer();
    }, () => all.render(props, query, filter)),
    onLoadMore: (props: any, query: string, filter: string | null) => on(props, (root) => {
      if (root.late) return root.more();
      if (root.view && root.view.onLoadMore) root.view.onLoadMore();
      return root.answer();
    }, () => all.render(props, query, filter)),
    onAction: (action: string, item: string | null, props: any, date?: string) => on(props, (root) => {
      const handlers = (root.view as any).handlers;
      const handler = handlers.get(handlerKey(item, action)) || handlers.get(handlerKey(null, action));
      if (!handler) throw new Error(`No action "${action}" here any more`);
      return root.act(() => handler(date));
    }, again),
    onSubmit: (raw: any, props: any) => on(props, (root) => {
      const view = root.view as any, values = root.values(raw), given: any = {};
      for (const [id, field] of view.fields) given[id] = field.read(values[id]);
      Object.assign(root.typed, values);
      return root.act(() => view.onSubmit && view.onSubmit(given));
    }, again),
    onChange: (field: string, raw: any, props: any) => on(props, (root) => {
      const id = root.fieldId(field), values = root.values(raw), f = (root.view as any).fields.get(id);
      Object.assign(root.typed, values);
      return f && f.onChange ? root.act(() => f.onChange(f.read(values[id]))) : undefined;
    }),
    // The pick made here reaches `render` too, which Blood Type calls next.
    onDropdownChange: (value: string, props: any) => on(props, (root) => { root.expected = true; root.pick(value); }),
    onSelectionChange: (item: string | null, props: any) => on(props, (root) => {
      const tell = (root.view as any).onSelect;
      return tell ? root.act(() => tell(item)) : root.late ? undefined : root.changes();
    }),
  };
  return all;
}

export function launch(ctx: any, config: host.Config, loaders: Loaders): void {
  host.attach(ctx, config);
  register(ctx, config, {
    run: (command, props) => command.mode === "no-view" ? noView(loaders, command, props)
      : { push: command.name + "-view", props: screens.launch({ arguments: props.arguments, launchContext: props.context }) },
    task: async (command) => { if (command.mode === "menu-bar") await menuBar(loaders, command); else await noView(loaders, command, { launchType: "background" }); },
    menu: async (given) => {
      const { command: name, item, action } = given.context || {}, command = config.commands.find((c) => c.name === name);
      if (!command) return undefined;
      const nav = await pressed(loaders, name, item, action);
      // What it did may change the menu.
      await menuBar(loaders, command);
      return nav;
    },
    tool: (name, hook, input) => tool(async () => {
      const main = await load(loaders, "tools/" + name);
      return { main, all: await loaders["tools/" + name]() };
    }, name, hook, input),
    widget: async (name, hook, action) => (hook === "render" ? card((await stand(loaders, "widgets/" + name)).data) : pressed(loaders, "widgets/" + name, null, action)),
    hooks: (_view, command) => hooks(command, loaders),
  });
}
