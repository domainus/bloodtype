// Registers an extension's commands with Blood Type. build.ts writes the entry that calls
// `launch` with the manifest, reduced to `Config`, and a loader for each command's module.
import * as host from "./host";
import * as screens from "./screens";
import { run, type Root } from "./root";
import { handlerKey } from "./actions";

type Loaders = Record<string, () => any>;

function entry(module: any, name: string): any {
  const made = module && module.default !== undefined ? module.default : module;
  const found = made && made.default !== undefined ? made.default : made;
  if (typeof found !== "function") throw new Error(`Command "${name}" has no default export to run`);
  return found;
}

/** Sees to preferences first, since a command's module may read them as it loads. */
async function load(loaders: Loaders, name: string): Promise<any> {
  await host.loadSecrets();
  const missing = host.missing();
  if (missing.length) throw new Error(`Set ${missing.join(", ")} in Settings → Extensions → ${host.config.title} first`);
  return entry(loaders[name](), name);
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

function addPreferences(ctx: any, config: host.Config): void {
  const add = (p: host.Pref, prefix: string) => {
    const kinds: Record<string, string> = { password: "secret", checkbox: "checkbox", dropdown: "dropdown" };
    const picked = p.data.find((d) => d.value === p.default);
    ctx.AddPreference({
      id: p.id, title: prefix + p.title, type: kinds[p.type] || "text", description: (p as any).description,
      default: p.type === "password" ? undefined : picked ? picked.title : p.default, options: p.type === "dropdown" ? p.data.map((d) => d.title) : undefined,
    });
  };
  for (const p of config.preferences) add(p, "");
  for (const c of config.commands) for (const p of c.preferences) add(p, c.title + ": ");
}

/** The hooks of a view: a command's own, or the one every pushed screen shares. */
function hooks(command: string | null, loaders: Loaders): any {
  const enter = (root: Root | undefined, props: any): string => {
    const name = command || (root ? root.command : "");
    host.enter(name, props && props.launchType);
    return name;
  };
  const on = async (props: any, act: (root: Root) => any): Promise<any> => {
    const root = screens.find(command || "", props);
    enter(root, props);
    return root && root.view ? act(root) : undefined;
  };
  return {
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
    }),
    onLoadMore: (props: any) => on(props, (root) => {
      if (root.late) return root.more();
      if (root.view && root.view.onLoadMore) root.view.onLoadMore();
      return root.answer();
    }),
    onAction: (action: string, item: string | null, props: any, date?: string) => on(props, (root) => {
      const handlers = (root.view as any).handlers;
      const handler = handlers.get(handlerKey(item, action)) || handlers.get(handlerKey(null, action));
      if (!handler) throw new Error(`No action "${action}" here any more`);
      return root.act(() => handler(date));
    }),
    onSubmit: (raw: any, props: any) => on(props, (root) => {
      const view = root.view as any, values = root.values(raw), given: any = {};
      for (const [id, field] of view.fields) given[id] = field.read(values[id]);
      Object.assign(root.typed, values);
      return root.act(() => view.onSubmit && view.onSubmit(given));
    }),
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
}

export function launch(ctx: any, config: host.Config, loaders: Loaders): void {
  host.attach(ctx, config);
  addPreferences(ctx, config);
  for (const command of config.commands) {
    const { name, title, subtitle, keywords, icon } = command;
    const shown = { id: name, title, subtitle, keywords, icon };
    if (command.mode === "no-view") {
      ctx.AddCommand(Object.assign({}, shown, { arguments: command.arguments, run: (props: any) => noView(loaders, command, props || {}) }));
      if (command.interval) ctx.AddBackgroundTask({ id: name, on: { every: command.interval }, run: async () => { await noView(loaders, command, { launchType: "background" }); } });
    } else if (command.arguments.length) {
      const view = name + "-view";
      ctx.AddView(Object.assign({ id: view, title, icon, hidden: true }, hooks(name, loaders)));
      ctx.AddCommand(Object.assign({}, shown, {
        arguments: command.arguments,
        run: (props: any) => ({ push: view, props: screens.launch({ arguments: props.arguments, launchContext: props.context }) }),
      }));
    } else ctx.AddView(Object.assign({}, shown, hooks(name, loaders)));
  }
  if (config.commands.some((c) => c.mode === "view")) ctx.AddView(Object.assign({ id: screens.PUSHED, title: config.title, hidden: true }, hooks(null, loaders)));
}
