import { afterAll, expect, test } from "bun:test";
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { join } from "node:path";
import * as r from "../../plugins/dictation/recorder.js";

// Real shell scripts with a stand-in recorder: no microphone is opened.
const box = mkdtempSync(join(tmpdir(), "dictation "));
afterAll(() => rmSync(box, { recursive: true, force: true }));
const recorder = join(box, "recorder");
writeFileSync(recorder, `#!/bin/sh\ntrap 'echo done >"$1"; exit 0' INT\necho part >"$1"\nwhile :; do sleep 0.1; done\n`);
chmodSync(recorder, 0o755);

const sh = (script: string, ...args: string[]) => {
  const p = Bun.spawnSync(["/bin/sh", "-c", script, "sh", ...args]);
  return { status: p.exitCode, out: p.stdout.toString(), err: p.stderr.toString() };
};

test("a recording starts once, and an interrupt lets it finish its file", () => {
  const dir = join(box, "it's $(audio)");
  const wav = join(dir, "recording.wav");
  expect(sh(r.START, dir, recorder, wav)).toMatchObject({ status: 0 });
  expect(sh(r.STATUS, dir).status).toBe(0);
  expect(sh(r.START, dir, recorder, wav).err).toContain("already recording");
  const take = join(box, "take.wav");
  expect(sh(r.STOP, dir, take).status).toBe(0);
  expect(readFileSync(take, "utf8")).toBe("done\n");
  expect(sh(r.STATUS, dir).status).not.toBe(0);
  expect(sh(r.STOP, dir, take).status).not.toBe(0);
});

test("a stale pid that is someone else's now is left alone", () => {
  const dir = join(box, "stale");
  const other = Bun.spawn(["sleep", "30"]);
  Bun.spawnSync(["mkdir", dir]);
  writeFileSync(join(dir, "pid"), `${other.pid}\n`);
  writeFileSync(join(dir, "recording.wav"), "x");
  expect(sh(r.STATUS, dir).status).not.toBe(0);
  sh(r.STOP, dir, join(box, "old.wav"));
  expect(other.exitCode).toBe(null);
  expect(() => process.kill(other.pid, 0)).not.toThrow();
  other.kill();
});

test("a recorder that fails says why, and leftovers are swept", () => {
  const dir = join(box, "failed");
  const ran = sh(r.START, dir, "/bin/sh", "-c", "echo no microphone >&2; exit 1");
  expect(ran.status).toBe(1);
  expect(ran.err).toContain("no microphone");
  writeFileSync(join(dir, "recording.wav"), "x");
  sh(r.SWEEP, dir);
  expect(existsSync(dir)).toBe(false);
});

test("a download is kept only with the right checksum", () => {
  const dir = join(box, "models");
  const good = createHash("sha256").update("model").digest("hex");
  Bun.spawnSync(["mkdir", dir]);
  // Whole already, so nothing is fetched.
  writeFileSync(join(dir, "m.bin.part"), "model");
  expect(sh(r.DOWNLOAD, "https://example.invalid/", dir, "m.bin", "5", good).status).toBe(0);
  expect(readFileSync(join(dir, "m.bin"), "utf8")).toBe("model");
  writeFileSync(join(dir, "n.bin.part"), "other");
  expect(sh(r.DOWNLOAD, "https://example.invalid/", dir, "n.bin", "5", good).status).toBe(2);
  expect(existsSync(join(dir, "n.bin.part"))).toBe(false);
});

test("the Python Whispers' text file is read back", () => {
  const { program, args } = r.transcribe("whisper", join(box, "take.wav"), box, "en", "");
  expect(program).toBe("/bin/sh");
  expect(args.slice(3, 7)).toEqual([box, "take", "whisper", join(box, "take.wav")]);
  writeFileSync(join(box, "take.txt"), "hello");
  expect(sh(args[1], box, "take", "true").out).toBe("hello");
  expect(r.transcribe("whisper-cli", "/a.wav", box, "auto", "/m.bin").args).toEqual(["-m", "/m.bin", "-f", "/a.wav", "-l", "auto", "-nt", "-np"]);
});

test("Whisper's marks aren't words", () => {
  expect(r.spoken("\n [BLANK_AUDIO]\n")).toBe("");
  expect(r.spoken(" Hello there.\n How are (you)? [MUSIC]\n")).toBe("Hello there. How are (you)?");
});

test("every recorder is limited and writes the file", () => {
  for (const t of [...r.RECORDERS.macos, ...r.RECORDERS.linux]) {
    const line = r.record(t, "/x/recording.wav", 300);
    expect(line).toContain("300");
    expect(line).toContain("/x/recording.wav");
  }
});
