// Rycast's speed budgets, measured from outside by strobe (github.com/anomalyco/strobe).
// Run: bunx @hona/strobe bench perf/rycast.bench.ts --head . --check   (each case once)
//      bunx @hona/strobe bench perf/rycast.bench.ts --base origin/main --head .   (a verdict)
// The app is driven through its own CLI (`rycast open`, `rycast search`), so the cases run the same
// on macOS and on a headless Linux box.
import { bench, native } from "@hona/strobe"

// One `rycast <args>` against the copy strobe launched (its own home and socket). The CLI process
// drops strobe's STROBE_* stamps, so strobe counts it as the driver, not as part of the app.
function rycast(ctx: any, ...args: string[]) {
  const env = Object.fromEntries(Object.entries(ctx.env as Record<string, string>).filter(([k]) => !k.startsWith("STROBE_")))
  const r = Bun.spawnSync([ctx.exe, ...args], { env })
  if (r.exitCode !== 0) throw new Error(`rycast ${args.join(" ")}: ${r.stderr.toString()}`)
}

const ready = /calculator: \d+ sets/

export default bench({
  targets: { app: native("rycast", { output: true }) },
  // Once per launch: wait for startup to finish, then show the panel once, so run 1 measures
  // neither startup nor the first window's creation (and, on a virtual display, the one focus loss
  // that hides a fresh window).
  setup: async (ctx: any) => {
    await ctx.waitForLine(ready, { since: "launch" })
    rycast(ctx, "open")
    await Bun.sleep(1500)
    if (Bun.spawnSync([ctx.exe, "launcher"], { env: ctx.env }).stdout.toString().includes("phase: open")) rycast(ctx, "hide")
  },
  cases: {
    // Cold start to the last startup step (the calculator's sets), with each step as a milestone.
    launch: {
      launch: {
        until: { milestone: "calc" },
        milestones: {
          calc: { match: ready },
          socket: { match: /control socket bound/ },
          plugins: { match: /loaded \d+ plugins/ },
          apps: { match: /scanned \d+ apps/ },
          // The launcher's first drawn frame. On macOS the hidden panel prepares it at launch
          // (Rune's `launcher_panel`); on Linux a hidden window draws nothing until it is first
          // summoned, so the milestone would never come there.
          ...(process.platform === "darwin" ? { frame: { match: /first frame drawn/ } } : {}),
        },
      },
    },
    // Summon the launcher, as the hotkey does. On Linux each summon runs `xdotool` to find the app
    // in front, a process that ends inside the run, so strobe refuses cpu.work there: run.duration
    // (the CLI's round trip, through the control socket) is the primary on every OS.
    summon: {
      primary: "run.duration",
      run: (ctx: any) => rycast(ctx, "open"),
      reset: (ctx: any) => rycast(ctx, "hide"),
    },
    // Rank "safari" one keystroke at a time, as root search does per keystroke, without the panel
    // (`rycast search`): a shown panel would break the profile's window: false.
    search: {
      primary: "cpu.work",
      run: (ctx: any) => {
        for (const q of ["s", "sa", "saf", "safa", "safar", "safari"]) rycast(ctx, "search", q)
      },
    },
    // Sitting in the background: what Rycast costs while nobody uses it.
    idle: {
      primary: "cpu.wakes",
      run: () => Bun.sleep(5000),
    },
  },
})
