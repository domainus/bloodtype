import { expect, test } from "bun:test";
import * as local from "../../plugins/automations/local.js";
import { describe as words, next, time } from "../../plugins/automations/schedule.js";

// The calculator's answer for New York, whose clocks change on Mar 8 and Nov 1, 2026.
const calc = async (query: string) => {
  const ms = Number(/\+ (\d+) s/.exec(query)![1]) * 1000;
  const f = Object.fromEntries(new Intl.DateTimeFormat("en-GB", { timeZone: "America/New_York", weekday: "short", day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" }).formatToParts(ms).map((p) => [p.type, p.value]));
  return { answer: `${f.weekday} ${f.day} ${f.month.slice(0, 3)} ${f.year}, ${f.hour}:${f.minute}` };
};
const week = 8 * 24 * 3600e3;
await local.load(calc, Date.UTC(2026, 11, 24), Date.UTC(2026, 11, 24) + week);
const at = (y: number, mo: number, d: number, h = 0, m = 0) => Date.UTC(y, mo - 1, d, h + 5, m);
const thursday = at(2026, 12, 24, 10);

test("once is due only while it lies ahead", () => {
  expect(next({ kind: "once", when: thursday + 1, label: "" }, thursday)).toBe(thursday + 1);
  expect(next({ kind: "once", when: thursday, label: "" }, thursday)).toBe(null);
});

test("a time of day is today's while it lies ahead, else the next day's", () => {
  expect(next({ kind: "daily", at: "10:30" }, thursday)).toBe(at(2026, 12, 24, 10, 30));
  expect(next({ kind: "daily", at: "10:00" }, thursday)).toBe(at(2026, 12, 25, 10));
});

test("weekdays skip the weekend, weekly waits for its day", () => {
  expect(next({ kind: "weekdays", at: "09:00" }, at(2026, 12, 25, 9))).toBe(at(2026, 12, 28, 9));
  expect(next({ kind: "weekly", at: "09:00", day: 4 }, thursday)).toBe(at(2026, 12, 31, 9));
  expect(next({ kind: "weekly", at: "11:00", day: 4 }, thursday)).toBe(at(2026, 12, 24, 11));
});

test("local time is learned from the calculator", async () => {
  expect(local.iso(thursday)).toBe("2026-12-24T10:00:00-05:00");
  expect(local.moment(2026, 11, 24, 10)).toBe(thursday);
});

test("a time of day stays the same across a change of the clocks", async () => {
  for (const [from, utc] of [["2026-03-07T20:00:00Z", 13], ["2026-10-31T20:00:00Z", 14]] as const) {
    const now = Date.parse(from);
    await local.load(calc, now, now + week);
    const due = next({ kind: "daily", at: "09:00" }, now)!;
    expect([new Date(due).getUTCHours(), local.date(due).getUTCHours()]).toEqual([utc, 9]);
  }
});

test("times as people type them", () => {
  expect(["9", "9:05", "09.30", "9pm", "12 am", "12:15pm"].map(time)).toEqual(["09:00", "09:05", "09:30", "21:00", "00:00", "12:15"]);
  expect(["", "24:00", "9:75", "13pm", "noon"].map(time)).toEqual([undefined, undefined, undefined, undefined, undefined]);
});

test("schedules in words", () => {
  expect(words({ kind: "every", ms: 3600e3 })).toBe("Every hour");
  expect(words({ kind: "every", ms: 900e3 })).toBe("Every 15 minutes");
  expect(words({ kind: "weekly", at: "09:00", day: 1 })).toBe("Mondays at 09:00");
});
