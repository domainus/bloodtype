// Tells Blood Type what an extension adds, and who does each thing: the runtime itself in the
// sandbox (launcher.ts), or its process outside of it (bun/proxy.ts).
import type { CommandConfig, Config, Pref } from "./host";

export const PUSHED = "raycast-pushed";
/** The command that a row of the menu bar runs, as only a plugin's own command can. */
export const MENU = "raycast-menu";
export const HOOKS = ["render", "onSearch", "onLoadMore", "onAction", "onSubmit", "onChange", "onDropdownChange", "onSelectionChange"];

export interface Does {
  /** A command's `run`: a no-view command, or one that opens the view `<name>-view`. */
  run(command: CommandConfig, props: any): any;
  task(command: CommandConfig): any;
  /** A row picked in the menu bar. */
  menu(props: any): any;
  /** `hook` is `run` or `confirm`. */
  tool(name: string, hook: string, input: any): any;
  /** `hook` is `render`, or `onAction` with the action. */
  widget(name: string, hook: string, action?: string): any;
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
  for (const c of [...(config.tools || []), ...(config.widgets || [])]) for (const p of c.preferences) add(p, c.title + ": ");
  for (const c of config.commands) {
    if (c.mode === "menu-bar") ctx.AddPreference({ id: `menubar.${c.name}`, title: `${c.title}: show in the menu bar`, type: "checkbox", description: "On Linux, in the system tray.", default: false });
  }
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
  const bars = config.commands.filter((c) => c.mode === "menu-bar");
  for (const command of bars) {
    const on: any[] = ["start", "preferences"];
    if (command.interval) on.push({ every: command.interval });
    ctx.AddBackgroundTask({ id: command.name, on, run: () => does.task(command) });
  }
  if (bars.length) ctx.AddCommand({ id: MENU, title: config.title, hidden: true, run: (props: any) => does.menu(props || {}) });
  for (const { name, title, description, input, instructions, asks } of config.tools || []) {
    ctx.AddTool({ id: name, title, description, input, instructions, confirm: asks ? (given: any) => does.tool(name, "confirm", given) : undefined, run: (given: any) => does.tool(name, "run", given) });
  }
  for (const { name, title, description, icon, interval } of config.widgets || []) {
    ctx.AddWidget({ id: name, title, description, icon, every: interval || "1m", render: () => does.widget(name, "render"), onAction: (action: string) => does.widget(name, "onAction", action) });
  }
  if (bars.length || (config.widgets || []).length || config.commands.some((c) => c.mode === "view")) ctx.AddView(Object.assign({ id: PUSHED, title: config.title, hidden: true }, does.hooks(PUSHED, null)));
}
