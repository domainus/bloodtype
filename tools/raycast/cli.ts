#!/usr/bin/env bun
// Translates a Raycast extension into a Blood Type plugin. See docs/raycast.md.
import { build, write, type Way } from "./src/build";
import { BuildError, type Diagnostic } from "./src/diagnostics";
import { buildSwift } from "./src/swift";

const USAGE = `usage:
  bun tools/raycast/cli.ts build EXTENSION_DIR --out PLUGIN_DIR [--id ID] [--permission NAME]... [--way sandbox|bun] [--force]
  bun tools/raycast/cli.ts check EXTENSION_DIR [--id ID] [--permission NAME]... [--way sandbox|bun]`;

function usage(why?: string): never {
  console.error(why ? `${why}\n${USAGE}` : USAGE);
  process.exit(2);
}

function say(diagnostics: Diagnostic[]): void { for (const d of diagnostics) console.error(`${d.level}: ${d.message}`); }

const [command, ...rest] = process.argv.slice(2);
if (command === "help" || command === "--help") { console.log(USAGE); process.exit(0); }
if (command !== "build" && command !== "check") usage(command ? `unknown command "${command}"` : undefined);
let dir: string | undefined, out: string | undefined, id: string | undefined, way: Way | undefined, force = false;
const permissions: string[] = [];
while (rest.length) {
  const word = rest.shift()!;
  const value = (): string => { const v = rest.shift(); if (v === undefined) usage(`${word} needs a value`); return v; };
  if (word === "--out") out = value();
  else if (word === "--id") id = value();
  else if (word === "--way") {
    const given = value();
    if (given !== "sandbox" && given !== "bun") usage("--way is sandbox or bun");
    way = given;
  } else if (word === "--permission") permissions.push(value());
  else if (word === "--force") force = true;
  else if (word.startsWith("-") || dir) usage(`unexpected "${word}"`);
  else dir = word;
}
if (!dir) usage("give the extension's folder");
if (command === "build" && !out) usage("build needs --out");

try {
  const built = await build(dir, { id, permissions, way });
  say(built.diagnostics);
  if (command === "build") {
    write(built, out!, force);
    say((await buildSwift(out!)).map((message) => ({ level: "warning", message })));
  }
  const { config } = built.extension;
  console.log(`${command === "build" ? `Built ${config.id} into ${out}` : `${config.id} builds`}: ${config.commands.map((c) => c.name).join(", ")}`);
  if (built.way === "bun") console.log("It runs in Bun, outside the sandbox (docs/raycast.md)");
  console.log(`permissions: ${built.permissions.join(", ") || "none"}`);
} catch (e) {
  if (!(e instanceof BuildError)) throw e;
  say(e.diagnostics);
  process.exit(1);
}
