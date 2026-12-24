/** What a build says: an error stops it, a warning names something that will work differently. */
export interface Diagnostic { level: "error" | "warning"; message: string }

export class BuildError extends Error {
  diagnostics: Diagnostic[];
  constructor(diagnostics: Diagnostic[]) {
    super(diagnostics.filter((d) => d.level === "error").map((d) => d.message).join("\n"));
    this.name = "BuildError";
    this.diagnostics = diagnostics;
  }
}

export class Report {
  all: Diagnostic[] = [];
  /** It builds for the sandbox, but part of it would be refused there. */
  misfit = false;
  error(message: string): void { this.all.push({ level: "error", message }); }
  warn(message: string): void { this.all.push({ level: "warning", message }); }
  /** Throws when anything so far was an error. */
  check(): void { if (this.all.some((d) => d.level === "error")) throw new BuildError(this.all); }
}
