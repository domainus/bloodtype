// The functions of an extension's Swift package (`swift:` imports). Its program, which
// src/swift.ts builds at install time, takes a function's name and its arguments as JSON, and
// prints the result as JSON, as github.com/raycast/extensions-swift-tools has it.
import { existsSync } from "node:fs";
import { execFile } from "./child_process";

/** `takes`: how many parameters the Swift function has. It wants all of them, `null` for one left out. */
export function swift(program: string, name: string, takes: number): (...args: any[]) => Promise<any> {
  return (...args) => new Promise((resolve, reject) => {
    const file = `${import.meta.dir}/swift/${program}`;
    if (process.platform !== "darwin") return reject(new Error("This part of the extension is written in Swift for macOS and doesn't run here"));
    if (!existsSync(file)) return reject(new Error("This part of the extension is written in Swift, which wasn't built: install Xcode, then reinstall the extension"));
    execFile(file, [name, ...Array.from({ length: takes }, (_, i) => JSON.stringify(args[i] ?? null))], { maxBuffer: 64 * 1024 * 1024 }, (e, out, err) => {
      if (e) return reject(new Error(err.trim() || e.message));
      // A program may print before its answer, which is the last line.
      const said = out.trimEnd().split("\n").pop()!;
      try { resolve(said ? JSON.parse(said) : undefined); } catch { reject(new Error(`Swift's ${name} answered something else than JSON`)); }
    });
  });
}

/** Raycast's Rust is for Windows alone (github.com/raycast/extensions-rust-tools). */
export function rust(name: string): () => Promise<never> {
  return () => Promise.reject(new Error(`"${name}" is written in Rust for Windows and doesn't run here`));
}
