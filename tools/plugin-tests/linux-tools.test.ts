// The Linux Tools screen against stand-ins of the script, and the script itself against stand-in programs.
import { afterAll, expect, test } from "bun:test";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { calls, load } from "./harness";

const roots: string[] = [];
afterAll(() => roots.forEach((r) => rmSync(r, { recursive: true })));

const STATUS = "kdotool\tno\thome\nplocate\tno\thome\nwl-clipboard\tyes\thome\ntesseract\tno\tbrew\nzbar\tno\tnone\n";

function screen(status = STATUS, failure = "") {
    const ran: string[][] = [];
    const h = load("linux-tools", {
        platform: "linux",
        services: {
            Process: {
                Run: async (_p: string, args: string[]) => {
                    ran.push(args.slice(1));
                    if (args[1] === "status") return { status: 0, stdout: status, stderr: "" };
                    return failure ? { status: 1, stdout: "", stderr: `noise\n${failure}\n` } : { status: 0, stdout: "", stderr: "" };
                },
            },
        },
    });
    return { h, ran, view: h.views.setup };
}

test("there is nothing of it on macOS", () => {
    const h = load("linux-tools", { platform: "macos" });
    expect([h.views, h.tasks]).toEqual([{}, {}]);
});

test("each tool says whether it is here and how it would come", async () => {
    const shown = await screen().view.render();
    expect(shown.items.map((i: any) => [i.id, i.icon.symbol, i.accessories[0].text])).toEqual([
        ["kdotool", "circle-alert", "Into your home folder"], ["plocate", "circle-alert", "Into your home folder"], ["wl-clipboard", "circle-check", "wl-clipboard"],
        ["tesseract", "circle-alert", "With Homebrew"], ["zbar", "circle-alert", "Not packaged for this system"],
    ]);
    expect(shown.items[0].actions[0]).toEqual({ id: "install", title: "Install kdotool" });
    // What no package has can't be installed, alone or with the rest.
    expect(shown.items[4].actions.map((a: any) => a.id)).toEqual(["all", "again"]);
    expect(shown.items[4].actions[0].title).toBe("Install All 3 Missing");
});

test("one or all are installed, and a failure says why", async () => {
    const a = screen();
    await a.view.onAction("install", "plocate");
    await a.view.onAction("all", "zbar");
    expect(a.ran.filter((r) => r[0] === "install")).toEqual([["install", "plocate"], ["install", "kdotool", "plocate", "tesseract"]]);
    const b = screen(STATUS, "No network");
    await b.view.onAction("install", "plocate");
    expect(calls(b.h, "Toast.Show").at(-1)![0]).toMatchObject({ style: "failure", message: "No network" });
});

test("only an index of Blood Type's own is made anew on time", async () => {
    const without = screen();
    await without.h.tasks.index.run({ on: "every" });
    expect(without.ran).toEqual([["status"]]);
    const own = screen(`${STATUS}index\t1700000000\n`);
    await own.h.tasks.index.run({ on: "every" });
    expect(own.ran).toEqual([["status"], ["index"]]);
});

/** Runs the script with only stand-in programs that write down how they were called. */
function script(programs: Record<string, string>, ...args: string[]) {
    const root = mkdtempSync(join(tmpdir(), "linux-tools-"));
    roots.push(root);
    const bin = join(root, "bin");
    mkdirSync(bin);
    for (const [name, body] of Object.entries(programs)) {
        writeFileSync(join(bin, name), `#!/bin/sh\necho "${name} $*" >> "${root}/log"\n${body}\n`);
        chmodSync(join(bin, name), 0o755);
    }
    const source = join(import.meta.dir, "../../plugins/linux-tools/tools.sh");
    const p = Bun.spawnSync(["/bin/sh", source, ...args], { env: { HOME: root, PATH: `${bin}:/usr/bin:/bin` } });
    const log = join(root, "log");
    return { status: p.exitCode, err: p.stderr.toString(), log: existsSync(log) ? readFileSync(log, "utf8") : "" };
}

// The computer running this may be of any kind: these hold wherever it isn't an image-based Linux itself.
test.skipIf(existsSync("/run/ostree-booted"))("an unknown name and a refused password install nothing", () => {
    expect(script({ dnf: "" }, "install", "kdotool; reboot")).toMatchObject({ status: 1, log: "" });
    const refused = script({ dnf: "", pkexec: "exit 126" }, "install", "plocate");
    expect(refused.status).toBe(126);
    expect(refused.log).toBe("pkexec /bin/sh -c dnf install -y plocate && updatedb\n");
});
