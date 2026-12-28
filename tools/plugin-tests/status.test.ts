// What the system's tools print, as the Battery and This Mac cards show it.
import { expect, test } from "bun:test";

const s = require("../../plugins/system/status.js");
const pmset = (rest: string, from = "Battery Power") => `Now drawing from '${from}'\n -InternalBattery-0 (id=1)\t${rest} present: true\n`;

test("a battery's level, whether it charges, and the time left", () => {
  expect(s.battery(pmset("80%; AC attached; not charging", "AC Power"))).toEqual({ level: 80, charging: false, plugged: true });
  expect(s.battery(pmset("80%; charging; 1:20 remaining", "AC Power"))).toEqual({ level: 80, charging: true, plugged: true, left: "1 h 20 min" });
  expect(s.battery(pmset("15%; discharging; 0:42 remaining"))).toEqual({ level: 15, charging: false, plugged: false, left: "42 min" });
  expect(s.battery(pmset("15%; discharging; (no estimate)"))).toEqual({ level: 15, charging: false, plugged: false });
  expect(s.battery("Now drawing from 'AC Power'\n")).toBeUndefined();
  expect(s.battery("55% Charging\n")).toEqual({ level: 55, charging: true, plugged: true });
  expect(s.battery("55% Discharging\n")).toEqual({ level: 55, charging: false, plugged: false });
  expect(s.battery("45% Unknown\nG502 Mouse\n")).toEqual({ level: 45, charging: false, plugged: false, of: "G502 Mouse" });
});

test("the battery's card", () => {
  expect(s.batteryCard(s.battery("15% Discharging"))).toMatchObject({ value: "15%", subtitle: "On battery", tint: "red", progress: 0.15 });
  expect(s.batteryCard(s.battery("55% Charging"))).toMatchObject({ subtitle: "Charging", tint: "green" });
  expect(s.batteryCard(undefined).value).toBeUndefined();
});

test("memory and disk, on both systems", () => {
  const vm = "(page size of 16384 bytes)\nPages wired down:   100.\nPages purgeable:  50.\nAnonymous pages:   300.\nPages occupied by compressor:   50.\n==\n16384000\n==\n";
  const df = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s5 1000 750 250 75% /System/Volumes/Data\n";
  expect(s.use(vm + df, true)).toEqual({ memory: 0.4, free: 256000, full: 0.75 });
  expect(s.use("MemTotal: 1000 kB\nMemFree: 1 kB\nMemAvailable: 750 kB\n==\n==\n" + df, false)).toEqual({ memory: 0.25, free: 256000, full: 0.75 });
  expect(s.useCard(s.use("", true))).toEqual({ value: "—", subtitle: "The system didn't say" });
  expect(s.useCard({ memory: 0.4, free: 212.4e9, full: 0.5 })).toMatchObject({ value: "212 GB free", subtitle: "40% of memory in use" });
  expect(s.size(1.5e12)).toBe("1.5 TB");
});

test("the programs run on this computer", async () => {
  const mac = process.platform === "darwin";
  if (!mac && process.platform !== "linux") return;
  const run = (args: string[]) => { const p = Bun.spawnSync(args); return p.stdout.toString(); };
  const u = s.use(run(mac ? s.MAC_USE : s.LINUX_USE), mac);
  expect(u.memory).toBeGreaterThan(0);
  expect(u.free).toBeGreaterThan(0);
  run(mac ? s.MAC_POWER : s.LINUX_POWER);
});
