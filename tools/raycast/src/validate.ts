// Checks a bundle for what Blood Type's sandbox refuses, before anyone installs it.
import type { Report } from "./diagnostics";

export function checkOutput(code: string, report: Report): void {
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
