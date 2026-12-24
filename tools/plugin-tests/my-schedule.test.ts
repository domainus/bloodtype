import { expect, test } from "bun:test";
import { due, plan } from "../../plugins/my-schedule/agenda.js";
import { free, mailto, text } from "../../plugins/my-schedule/availability.js";
import { fields, KEEP, read } from "../../plugins/my-schedule/draft.js";
import { detect } from "../../plugins/my-schedule/meeting.js";
import { calls, load } from "./harness";

const at = (d: number, h: number, m = 0) => new Date(2026, 11, d, h, m).getTime();
const hm = (ms: number) => new Date(ms).toTimeString().slice(0, 5);
const slots = (days: { start: number; end: number }[][]) => days.map((d) => d.map((s) => `${hm(s.start)}-${hm(s.end)}`));
const MEET = "https://meet.google.com/abc-defg-hij";
let n = 0;
const event = (start: number, end: number, over: any = {}): any => ({ id: `e${++n}`, itemId: "i", title: "Standup", start, end, allDay: false, calendar: "work", status: "accepted", attendees: 2, url: MEET, repeats: false, ...over });

test("free time is what overlapping events leave of the working day", () => {
  const busy = [{ start: at(24, 10), end: at(24, 11) }, { start: at(24, 10, 30), end: at(24, 12) }, { start: at(24, 12, 20), end: at(24, 13) }, { start: at(24, 16), end: at(24, 19) }];
  expect(slots(free(busy, at(24, 7), [9, 17], 1))).toEqual([["09:00-10:00", "13:00-16:00"]]);
});

test("it starts from now, skips the weekend and a day that is over", () => {
  const days = free([], at(24, 14, 5), [9, 17], 3);
  expect(slots(days)).toEqual([["14:15-17:00"], ["09:00-17:00"], ["09:00-17:00"]]);
  expect(new Date(days[2][0].start).getDate()).toBe(28);
  expect(new Date(free([], at(24, 18), [9, 17], 1)[0][0].start).getDate()).toBe(25);
  expect(slots(free([{ start: at(23, 0), end: at(26, 0) }], at(24, 8), [9, 17], 2))).toEqual([[], []]);
});

test("it reads as a message", () => {
  expect(text([[{ start: at(24, 9), end: at(24, 10) }], []], hm)).toMatch(/^I'm free at these times \(UTC[+−]\d\d:\d\d\):\n• Thu, Dec 24: 09:00 – 10:00$/);
  expect(text([[]], hm)).toBe("");
});

test("mail addresses can't add headers", () => {
  expect(mailto(["a+b@x.org", "c@y.org?bcc=evil@z.org"], "Q&A")).toBe("mailto:a%2Bb@x.org,c@y.org%3Fbcc%3Devil@z.org?subject=Q%26A");
});

test("the manual's other providers are known, and their other pages aren't meetings", () => {
  for (const [url, provider] of [["https://app.slack.com/huddle/T1/C1", "slack"], ["https://facetime.apple.com/join#v=1&p=x", "faceTime"], ["https://meet.around.co/r/x", "around"], ["https://riverside.fm/studio/x", "riverside"], ["https://streamyard.com/abc", "streamYard"], ["https://meetings.chorus.ai/x", "chorus"]]) expect(detect([url])?.provider as string).toBe(provider);
  expect(detect(["https://app.slack.com/client/T1/C1"])).toBe(null);
});

const five = { show: "5 minutes before", linksOnly: true, hide: "When it ends" };

test("the menu bar shows an event from its lead to its end, and wakes only when that changes", () => {
  const e = event(at(24, 9), at(24, 9, 30));
  const p = (now: number, s: any = five, dismissed: string[] = []) => plan([e], s, now, dismissed, true);
  expect(p(at(24, 8))).toEqual({ next: at(24, 8, 55) });
  expect(p(at(24, 8, 55)).item?.title).toBe("Standup · in 5 min");
  // Each minute while it counts down, from any second.
  expect(p(at(24, 8, 56) + 20e3).next).toBe(at(24, 8, 57));
  expect(p(at(24, 8, 59)).next).toBe(at(24, 9));
  expect(p(at(24, 9))).toMatchObject({ item: { title: "Standup · now" }, next: at(24, 9, 30) });
  expect(p(at(24, 9), { ...five, hide: "5 minutes after it starts" }).next).toBe(at(24, 9, 5));
  expect(p(at(24, 9, 30))).toEqual({ next: at(25, 0) });
  expect(p(at(24, 9), five, [e.id]).item).toBe(undefined);
  expect(p(at(24, 9), { ...five, show: "Never" })).toEqual({ next: null });
  // Further off it tells the time, with nothing to wake for until the last hour.
  expect(p(at(24, 7), { ...five, show: "Upcoming events" })).toMatchObject({ item: { title: "Standup · 9:00 AM" }, next: at(24, 8) });
  expect(p(at(24, 10), { ...five, show: "Always" }).item?.title).toBe("");
});

test("the next event takes over five minutes before it starts", () => {
  const events = [event(at(24, 9), at(24, 10), { title: "Long" }), event(at(24, 9, 30), at(24, 10), { title: "Next" })];
  const s = { ...five, show: "1 hour before" };
  expect(plan(events, s, at(24, 9, 10), [], true)).toMatchObject({ item: { title: "Long · now" }, next: at(24, 9, 25) });
  expect(plan(events, s, at(24, 9, 25), [], true).item?.title).toBe("Next · in 5 min");
});

test("events with no link show only when asked to, and never an all-day one as the current", () => {
  const events = [event(at(24, 0), at(25, 0), { allDay: true, url: undefined }), event(at(24, 9), at(24, 10), { url: undefined })];
  expect(plan(events, five, at(24, 9), [], true).item).toBe(undefined);
  const { item } = plan(events, { ...five, linksOnly: false }, at(24, 9), [], true);
  expect(item?.rows.map((r) => r.type || r.command)).toEqual(["dismiss-event", "separator", "header", "open-event", "open-event", "separator", "schedule", "open-event"]);
  // A calendar file's event has no app to open in.
  expect(plan(events, { ...five, linksOnly: false }, at(24, 9), [], false).item?.rows.some((r) => r.command === "open-event")).toBe(false);
});

test("only what the user is going to is joined unasked", () => {
  const auto = { auto: true, lead: 1 };
  const now = at(24, 8);
  const mine = event(at(24, 9), at(24, 10));
  expect(due([mine], auto, now, new Set())).toMatchObject({ at: at(24, 9), joins: true });
  for (const status of ["pending", "tentative", "none"]) expect(due([{ ...mine, status }], auto, now, new Set())).toMatchObject({ at: at(24, 8, 59), joins: false });
  expect(due([{ ...mine, status: "pending" }], { auto: true }, now, new Set())).toBe(undefined);
  expect(due([{ ...mine, status: "declined" }], auto, now, new Set())).toBe(undefined);
  expect(due([mine], auto, at(24, 9, 2), new Set())).toBe(undefined);
  expect(due([mine], auto, now, new Set([mine.id]))).toBe(undefined);
});

const calendars = [{ id: "work", title: "Work", source: "x", color: "#fff", writable: true }, { id: "home", title: "Home", source: "x", color: "#fff", writable: true }];
const values = (e?: any) => Object.fromEntries(fields(calendars, e, {}, at(24, 8, 10)).map((f) => [f.id, f.value])) as any;

test("a new event is what the form says", () => {
  const v = { ...values(), title: " Lunch ", url: "x.org/a", reminder: "10 minutes before", calendar: "Home · x" };
  expect(read(v, calendars)).toEqual({ errors: {}, draft: { title: "Lunch", calendar: "home", allDay: false, start: at(24, 8, 30), end: at(24, 9, 30), url: "https://x.org/a", reminder: 10 } });
  expect(read({ ...v, allDay: true }, calendars).draft).toMatchObject({ allDay: true, start: at(24, 0) });
  expect(Object.keys(read({ title: "", start: null, end: v.end, calendar: "?" }, calendars).errors)).toEqual(["title", "start", "calendar"]);
  expect(read({ ...v, end: v.start }, calendars).errors.end).toBeTruthy();
});

test("an edit saves only what changed", () => {
  const e = event(at(24, 9, 0) + 30e3, at(24, 10), { location: "Room", notes: "n" });
  const v = values(e);
  expect(v.reminder).toBe(KEEP);
  expect(read(v, calendars, e).draft).toEqual({ id: e.id });
  expect(read({ ...v, location: "", reminder: "None" }, calendars, e).draft).toEqual({ id: e.id, location: null, reminder: null });
  // An all-day event ends at the last moment of its day or the next midnight: either is unchanged.
  for (const end of [at(25, 0), at(25, 0) - 1000]) {
    const day = event(at(24, 0), end, { allDay: true });
    expect(read(values(day), calendars, day).draft).toEqual({ id: day.id });
  }
});

function schedule(events: any[], given: any = {}) {
  const log: any[] = [];
  const Calendar = {
    Access: async () => "granted", RequestAccess: async () => "granted", Calendars: async () => calendars, Attendees: async () => [],
    Events: async () => events, Save: async (d: any) => void log.push(["save", d]), Delete: async (id: string) => void log.push(["delete", id]),
  };
  return { h: load("my-schedule", { platform: "macos", ...given, services: { Calendar } }), log };
}

test("a calendar left out shows nowhere", async () => {
  const now = Date.now();
  const { h } = schedule([event(now - 60e3, now + 3600e3)], { prefs: { menuBar: "Always" } });
  await h.tasks.agenda.run({ on: "start" });
  expect(calls(h, "MenuBar.Show")[0][0].title).toBe("Standup · now");
  await h.views.calendars.onSubmit({ work: false, home: true });
  expect(h.store.hidden).toEqual(["work"]);
  await h.tasks.agenda.run({ on: "manual" });
  expect(calls(h, "MenuBar.Show")[1][0].title).toBe("");
  expect((await h.views.schedule.render({}, "", null)).sections).toEqual([]);
});

test("events are created and deleted through the calendar", async () => {
  const now = Date.now();
  const e = event(now + 60e3, now + 3600e3, { status: "none", attendees: 0, repeats: true });
  const { h, log } = schedule([e]);
  expect(await h.views.create.onSubmit({ ...values(), title: "Lunch" })).toEqual({ pop: true });
  expect(log[0][1]).toMatchObject({ title: "Lunch", calendar: "work" });
  expect(await h.views.create.onSubmit({ ...values(), title: "" })).toEqual({ reload: true });
  expect((await h.views.create.render({})).fields[0].error).toBeTruthy();
  expect(await h.views.schedule.onAction("delete", e.id, {})).toEqual({ reload: true });
  expect(log[1]).toEqual(["delete", e.id]);
  expect(calls(h, "Alert.Confirm")[0][0].message).toContain("Only this one");
});

test("calendar files are only read", async () => {
  const { h } = schedule([event(Date.now(), Date.now() + 3600e3, { status: "pending" })], { platform: "linux" });
  expect(h.views.create).toBe(undefined);
  const shown = await h.views.schedule.render({}, "", null);
  const titles = shown.sections.flatMap((s: any) => s.items).flatMap((i: any) => i.actions).map((a: any) => a.title);
  expect(titles).not.toContain("Answer in Calendar");
  expect(titles).not.toContain("Open in Calendar");
});
