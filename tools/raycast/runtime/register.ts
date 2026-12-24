// Tells Blood Type what an extension adds, and who does each thing: the runtime itself in the
// sandbox (launcher.ts), or its process outside of it (bun/proxy.ts).
import type { CommandConfig, Config, Pref } from "./host";

export const PUSHED = "raycast-pushed";
export const HOOKS = ["render", "onSearch", "onLoadMore", "onAction", "onSubmit", "onChange", "onDropdownChange", "onSelectionChange"];

export interface Does {
  /** A command's `run`: a no-view command, or one that opens the view `<name>-view`. */
  run(command: CommandConfig, props: any): any;
  task(command: CommandConfig): any;
  /** The hooks of a view: a command's own, or with null the one every pushed screen shares. */
  hooks(view: string, command: string | null): any;
}

function addPreferences(ctx: any, config: Config): void {
  const add = (p: Pref, prefix: string) => {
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

export function register(ctx: any, config: Config, does: Does): void {
  addPreferences(ctx, config);
  for (const command of config.commands) {
    const { name, title, subtitle, keywords, icon } = command;
    const shown = { id: name, title, subtitle, keywords, icon };
    const run = (props: any) => does.run(command, props || {});
    if (command.mode === "no-view") {
      ctx.AddCommand(Object.assign({}, shown, { arguments: command.arguments, run }));
      if (command.interval) ctx.AddBackgroundTask({ id: name, on: { every: command.interval }, run: () => does.task(command) });
    } else if (command.arguments.length) {
      const view = name + "-view";
      ctx.AddView(Object.assign({ id: view, title, icon, hidden: true }, does.hooks(view, name)));
      ctx.AddCommand(Object.assign({}, shown, { arguments: command.arguments, run }));
    } else ctx.AddView(Object.assign({}, shown, does.hooks(name, name)));
  }
  if (config.commands.some((c) => c.mode === "view")) ctx.AddView(Object.assign({ id: PUSHED, title: config.title, hidden: true }, does.hooks(PUSHED, null)));
}
