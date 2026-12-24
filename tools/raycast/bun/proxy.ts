// What Blood Type loads of an extension that runs outside the sandbox: the same commands, views,
// preferences and tasks, each handing its work to the extension's process.
import type { Config } from "../runtime/host";
import { HOOKS, MENU, register } from "../runtime/register";
import { Link } from "./link";

export function proxy(ctx: any, config: Config): void {
  const prefs = config.preferences.concat(...[...config.commands, ...(config.tools || []), ...(config.widgets || [])].map((c) => c.preferences))
    .filter((p) => p.type !== "password").map((p) => p.id).concat(config.commands.filter((c) => c.mode === "menu-bar").map((c) => `menubar.${c.name}`));
  const link = new Link(ctx, prefs);
  register(ctx, config, {
    run: (command, props) => link.hook({ kind: "command", id: command.name }, [props]),
    task: (command) => link.hook({ kind: "task", id: command.name }, []),
    menu: (props) => link.hook({ kind: "command", id: MENU }, [props]),
    tool: (id, hook, input) => link.hook({ kind: "tool", id, hook }, [input]),
    widget: (id, hook, action) => link.hook({ kind: "widget", id, hook }, [action]),
    hooks: (id) => {
      const all: any = {};
      for (const hook of HOOKS) all[hook] = (...args: any[]) => link.hook({ kind: "view", id, hook }, args);
      return all;
    },
  });
}
