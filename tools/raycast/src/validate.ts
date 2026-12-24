// Checks a bundle for what Blood Type's sandbox refuses, before anyone installs it.
import type { Report } from "./diagnostics";

/** libs/plugins/sandbox.blood's SOURCE_BYTES, with room for Blood Type's own runtime. */
const MOST_BYTES = 15_900_000;

export function checkOutput(code: string, report: Report): void {
  if (Buffer.byteLength(code) > MOST_BYTES) report.error("The bundle is larger than the 16 MB a plugin's code may be");
  // A real parser tells code from strings and comments. `scan` leaves out `require` calls.
  const parser = new Bun.Transpiler({ loader: "js" });
  const imports = parser.scanImports(code), { exports } = parser.scan(code);
  if (exports.length) report.error(`The bundle has ESM exports (${exports.join(", ")})`);
  for (const i of imports) {
    if (i.kind !== "require-call") report.error(`The bundle has an ESM import of "${i.path}"`);
    else if (i.path !== "@bloodtype/plugin") report.error(`The bundle requires "${i.path}", which a plugin can't`);
  }
  if (/\bthis\.#[A-Za-z_]/.test(code)) report.error("Private class members (#name) don't run in Psychoscript: use TypeScript's `private` in the extension, or another version of the package that has them");
  if (/^\s*static\s*\{/m.test(code)) report.error("Class static blocks don't run in Psychoscript");
}
