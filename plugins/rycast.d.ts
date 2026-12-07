// Rycast plugin contract 0.1: TypeScript ambient declarations for Psychoscript JS plugins.
// Generated from crates/rycast-plugin-spec/contract.json by `cargo run -p rycast-plugin-spec -- --write`. Do not edit.
// Type-check plugins with `tsc --noEmit -p plugins/tsconfig.json`.

/** A command the launcher lists and runs. */
interface CommandSpec {
    /** Unique within the plugin. The launcher's id for it is `<plugin id>.<id>`. */
    id: string;
    /** What the launcher lists. */
    title: string;
    /** A quiet detail beside the title. */
    subtitle?: string;
    /** Extra words the search field matches. */
    keywords?: string[];
    /** Runs when the command is picked. */
    run: () => void | Promise<void>;
}

/** Writes to the host's log, prefixed with the plugin's id. `ctx.GetService("Log")`. */
interface LogService {
    /** An informational line. */
    Info(message: string): void;
    /** A warning. */
    Warn(message: string): void;
}

/** Every service, by the name `ctx.GetService` takes. */
interface Services {
    Log: LogService;
}

/** What a plugin's setup function receives. */
interface LauncherContext {
    /** The plugin's id. */
    readonly id: string;
    /** The contract version the host implements, such as `"0.1"`. */
    readonly contract: string;
    /** Returns a host service by name. A typo in the name is a type error. */
    GetService<K extends keyof Services>(name: K): Services[K];
    /** Adds a command to the launcher. The host withdraws it when the plugin unloads. */
    AddCommand(spec: CommandSpec): void;
}

/** What `defineLauncher` returns. Export it from the entry module. */
interface PluginDefinition {
    readonly __kind: "launcher";
}

/** `require("@rycast/plugin")`. */
interface PluginLibrary {
    /** The contract version the host implements, such as `"0.1"`. */
    readonly contract: string;
    /** Defines the plugin: `setup` runs once when it loads. Export the result from `init.js` (`module.exports = plugin.defineLauncher(...)`). */
    defineLauncher(setup: (ctx: LauncherContext) => void): PluginDefinition;
}

/** Loads a host module (`@rycast/*`) or a local plugin module (`@self/*`, `./...`). */
declare function require(id: "@rycast/plugin"): PluginLibrary;
declare function require(id: string): any;

declare var module: { exports: any };
declare var exports: any;

declare module "@rycast/plugin" {
    const plugin: PluginLibrary;
    export = plugin;
}

declare module "@self/*" {
    const mod: any;
    export = mod;
}
