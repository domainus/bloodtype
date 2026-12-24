import { afterAll, expect, test } from "bun:test";
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { join } from "node:path";
import * as r from "../../plugins/dictation/recorder.js";
import * as s from "../../plugins/dictation/styles.js";
import { calls, load } from "./harness";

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

const mail = { name: "Mail", bundleId: "com.apple.mail", pid: 1 };
const mine = { id: "own-1", name: "Support", symbol: "pen-line", prompt: "Be kind.", apps: ["mail"] };

test("an app gets its style, the user's own first", () => {
  expect(s.pick(s.all([]), mail, "light").id).toBe("email");
  expect(s.pick(s.all([mine]), mail, "light").id).toBe("own-1");
  expect(s.pick(s.all([]), { name: "Zed" }, "strong").id).toBe("strong");
  expect(s.pick(s.all([]), undefined, "gone").id).toBe("light");
  const changed = { ...s.BUILT_IN[3], apps: ["Zed"] };
  expect(s.all([changed]).length).toBe(s.BUILT_IN.length);
  expect(s.pick(s.all([changed]), mail, "light").id).toBe("light");
});

test("the vocabulary keeps each word once, up to its limits", () => {
  expect(s.add(["Ada"], "Bob, Cy\nBob, ada")).toEqual({ words: ["Ada", "Bob", "Cy"] });
  expect(s.add(["Ada"], "ada").why).toContain("already");
  expect(s.add([], " ").why).toBeTruthy();
  expect(s.add([], "x".repeat(41)).why).toBeTruthy();
  expect(s.add(Array.from({ length: 50 }, (_, i) => `w${i}`), "one more").why).toContain("50");
  const hint = s.hint(["Ada", "Bob"]);
  expect(r.transcribe("whisper-cli", "/a.wav", box, "auto", "/m.bin", hint).args.slice(-2)).toEqual(["--prompt", hint]);
  expect(r.transcribe("whisper", "/a.wav", box, "en", "", hint).args.slice(-2)).toEqual(["--initial_prompt", hint]);
  expect(r.transcribe("mlx_whisper", "/a.wav", box, "en", "", hint).args.slice(-2)).toEqual(["--initial-prompt", hint]);
});

/** Dictation with a recorder and a Whisper that hear `heard`. */
function speaking(heard: string, prefs: Record<string, unknown>, store: Record<string, any> = {}) {
  const ran: any[] = [];
  const programs: any[] = [];
  const h = load("dictation", {
    platform: "macos", prefs, store: { until: Date.now() + 60_000, ...store },
    services: {
      Process: { Run: async (program: string, args: string[]) => {
        programs.push([program, ...args]);
        const script = args[1];
        const stdout = program === "whisper-cli" ? heard : script === r.FIND ? "ffmpeg\nwhisper-cli\n" : script === r.LOCATE ? "/m.bin" : "";
        return { status: 0, stdout, stderr: "" };
      } },
      BloodType: { Run: async (name: string, given: any) => { ran.push([name, given]); return name === "ai.ask" ? { reply: "answer", text: "Tidied." } : { reply: "done", message: "" }; } },
      Apps: { Frontmost: async () => { ran.push(["frontmost"]); return mail; }, Running: async () => [mail] },
    },
  });
  return { h, ran, programs };
}

test("with the clean-up off nothing goes to a model, not even the app's name", async () => {
  const { h, ran, programs } = speaking("um hello", { model: "/m.bin" }, { words: ["Ada"] });
  await h.commands.dictate.run();
  expect(ran).toEqual([]);
  expect(calls(h, "Paste.Text")).toEqual([["um hello", { enter: false }]]);
  expect(programs.find((p) => p[0] === "whisper-cli").join(" ")).toContain("Names and terms: Ada.");
});

test("with it on the app picks the style and is named, and Return follows if asked", async () => {
  const { h, ran } = speaking("um hello", { model: "/m.bin", clean: true, enter: true }, { words: ["Ada"] });
  await h.commands.dictate.run();
  const { prompt, bare } = ran.find((c) => c[0] === "ai.ask")[1];
  expect(bare).toBe(true);
  for (const part of ["as an email", "“Mail”", "Ada", "um hello"]) expect(prompt).toContain(part);
  expect(calls(h, "Paste.Text")).toEqual([["Tidied.", { enter: true }]]);
  const plain = speaking("um hello", { model: "/m.bin", clean: true, auto: false }, { style: "none" });
  await plain.h.commands.dictate.run();
  expect(plain.ran.filter((c) => c[0] === "ai.ask")).toEqual([]);
});

test("words go to a note or to Quick AI instead of the app", async () => {
  const note = speaking("buy milk", { model: "/m.bin" });
  await note.h.commands.note.run();
  expect(note.ran).toEqual([["notes.new", { text: "buy milk" }]]);
  const ask = speaking("why is the sky blue", { model: "/m.bin", clean: true });
  await ask.h.commands.ask.run();
  expect(ask.ran).toEqual([["ai.open", { prompt: "why is the sky blue", ask: true }]]);
  expect(calls(ask.h, "Paste.Text")).toEqual([]);
});

test("a style is made, edited and deleted; a ready-made one is reset", async () => {
  const { h } = speaking("", {}, {});
  const form = h.views.style;
  expect(form.onSubmit({ name: "", prompt: "" }, {})).toEqual({ reload: true });
  const shown = await form.render({});
  expect(shown.fields.filter((f: any) => f.error).map((f: any) => f.id)).toEqual(["name", "prompt"]);
  form.onSubmit({ name: "Support", prompt: "Be kind.", apps: "Mail, Zed" }, {});
  const id = h.store.styles[0].id;
  expect(h.store.styles[0].apps).toEqual(["Mail", "Zed"]);
  form.onSubmit({ name: "Help", prompt: "Be kind.", apps: "" }, { id });
  form.onSubmit({ name: "Email", prompt: "Shorter.", apps: "Mail" }, { id: "email" });
  expect(h.store.styles.map((x: any) => x.name)).toEqual(["Help", "Email"]);
  await h.views.styles.onAction("use", id);
  await h.views.styles.onAction("delete", id);
  await h.views.styles.onAction("delete", "email");
  expect(h.store).toMatchObject({ styles: [] });
  expect(h.store.style).toBeUndefined();
});
