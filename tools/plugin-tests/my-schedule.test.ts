import { expect, test } from "bun:test";
import { free, mailto, text } from "../../plugins/my-schedule/availability.js";
import * as local from "../../plugins/my-schedule/local.js";
import { args, BLOCK, DELETE, problem } from "../../plugins/my-schedule/calendar-app.js";

// A computer two hours ahead of UTC.
const calc = async (query: string) => {
  const d = new Date(Number(/\+ (\d+) s/.exec(query)![1]) * 1000 + 7200e3).toUTCString();
  return { answer: `${d.slice(0, 3)} ${d.slice(5, 16)}, ${d.slice(17, 22)}` };
};
await local.load(calc, Date.UTC(2026, 11, 20), Date.UTC(2026, 11, 31));
const at = (d: number, h: number, m = 0) => Date.UTC(2026, 11, d, h - 2, m);
const hm = (ms: number) => local.date(ms).toISOString().slice(11, 16);
const slots = (days: { start: number; end: number }[][]) => days.map((d) => d.map((s) => `${hm(s.start)}-${hm(s.end)}`));

test("free time is what overlapping events leave of the working day", () => {
  const busy = [{ start: at(24, 10), end: at(24, 11) }, { start: at(24, 10, 30), end: at(24, 12) }, { start: at(24, 12, 20), end: at(24, 13) }, { start: at(24, 16), end: at(24, 19) }];
  expect(slots(free(busy, at(24, 7), [9, 17], 1))).toEqual([["09:00-10:00", "13:00-16:00"]]);
});

test("it starts from now, skips the weekend and a day that is over", () => {
  const days = free([], at(24, 14, 5), [9, 17], 3);
  expect(slots(days)).toEqual([["14:15-17:00"], ["09:00-17:00"], ["09:00-17:00"]]);
  expect(local.date(days[2][0].start).getUTCDate()).toBe(28);
  expect(local.date(free([], at(24, 18), [9, 17], 1)[0][0].start).getUTCDate()).toBe(25);
  expect(slots(free([{ start: at(23, 0), end: at(26, 0) }], at(24, 8), [9, 17], 2))).toEqual([[], []]);
});

test("it reads as a message", () => {
  expect(text([[{ start: at(24, 9), end: at(24, 10) }], []], hm)).toMatch(/^I'm free at these times \(UTC\+02:00\):\n• Thu, Dec 24: 09:00 – 10:00$/);
  expect(text([[]], hm)).toBe("");
});

test("mail addresses can't add headers", () => {
  expect(mailto(["a+b@x.org", "c@y.org?bcc=evil@z.org"], "Q&A")).toBe("mailto:a%2Bb@x.org,c@y.org%3Fbcc%3Devil@z.org?subject=Q%26A");
});

// The scripts run against a stand-in for Calendar.app.
function calendar(events: any[], over: any = {}) {
  const deleted: any[] = [];
  const list = Object.assign(events.map((e) => ({ summary: () => e.title, startDate: () => new Date(e.start), endDate: () => new Date(e.end), recurrence: () => e.repeats || "", e })), {
    whose: () => () => list,
  }) as any;
  const cal = { name: () => "Work", calendarIdentifier: () => "id-1", writable: () => true, events: list, ...over };
  const app = { calendars: () => [cal], Event: (props: any) => props, delete: (x: any) => deleted.push(x.e) };
  const run = (script: string, title: string, start: number, end: number, id = "id-1") =>
    new Function("Application", `${script}; return run;`)(() => app)(args(script, { id, title: "Work" }, { title, start, end }).slice(4));
  return { run, deleted, list };
}

test("delete takes exactly the one event asked for", () => {
  const e = { title: "Lunch", start: at(24, 12), end: at(24, 13) };
  const c = calendar([e, { ...e, title: "Other" }, { ...e, start: at(24, 14) }]);
  expect(c.run(DELETE, "Lunch", e.start, e.end)).toBe("done");
  expect(c.deleted).toEqual([e]);
  for (const [events, why] of [[[], "missing"], [[e, e], "several"], [[{ ...e, repeats: "FREQ=DAILY" }], "repeats"]] as const) {
    const other = calendar([...events]);
    expect(other.run(DELETE, "Lunch", e.start, e.end)).toBe(why);
    expect(other.deleted).toEqual([]);
  }
});

test("block adds one event, not to a calendar that can't take it", () => {
  const c = calendar([]);
  expect(c.run(BLOCK, 'A "quoted" title', at(24, 9), at(24, 10))).toBe("done");
  expect(c.list[0]).toEqual({ summary: 'A "quoted" title', startDate: new Date(at(24, 9)), endDate: new Date(at(24, 10)) });
  expect(calendar([], { writable: () => false }).run(BLOCK, "x", 0, 1)).toBe("readonly");
  expect(calendar([], { calendarIdentifier: () => { throw new Error(); } }).run(BLOCK, "x", 0, 1)).toBe("done");
  expect(calendar([], { name: () => "Home" }).run(BLOCK, "x", 0, 1, "id-2")).toBe("calendar");
});

test("why Calendar refused", () => {
  expect(problem({ status: 0, stdout: "done\n", stderr: "" })).toBe(undefined);
  expect(problem({ status: 0, stdout: "repeats\n", stderr: "" })).toContain("repeats");
  expect(problem({ status: 1, stdout: "", stderr: "execution error: Not authorized to send Apple events to Calendar. (-1743)" })).toContain("Automation");
});
