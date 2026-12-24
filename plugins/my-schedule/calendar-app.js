// Changes to the Mac's calendars go through Calendar.app, as Blood Type's own access only reads. The
// scripts are fixed JavaScript for Automation; what they work on reaches them as arguments.

// The calendar with id `argv[0]`, or by its name `argv[1]` where Calendar won't give ids.
const FIND = `
function calendar(app, id, name) {
    const all = app.calendars();
    const has = (c) => { try { return c.calendarIdentifier() === id; } catch (e) { return false; } };
    const same = all.filter((c) => c.name() === name);
    return all.find(has) || (same.length === 1 ? same[0] : undefined);
}`;

const BLOCK = `${FIND}
function run(argv) {
    const app = Application("Calendar");
    const c = calendar(app, argv[0], argv[1]);
    if (!c) return "calendar";
    if (!c.writable()) return "readonly";
    c.events.push(app.Event({ summary: argv[2], startDate: new Date(Number(argv[3])), endDate: new Date(Number(argv[4])) }));
    return "done";
}`;

// Calendar's scripting knows a repeating event only as the whole series, so one that repeats is
// left alone, as is anything that doesn't match exactly one event.
const DELETE = `${FIND}
function run(argv) {
    const app = Application("Calendar");
    const c = calendar(app, argv[0], argv[1]);
    if (!c) return "calendar";
    if (!c.writable()) return "readonly";
    const start = Number(argv[3]), end = Number(argv[4]);
    const near = (date, ms) => Math.abs(date.getTime() - ms) < 1000;
    const found = c.events.whose({ _and: [{ startDate: { _greaterThan: new Date(start - 1000) } }, { startDate: { _lessThan: new Date(start + 1000) } }] })()
        .filter((e) => e.summary() === argv[2] && near(e.startDate(), start) && near(e.endDate(), end));
    if (found.length !== 1) return found.length ? "several" : "missing";
    if (found[0].recurrence()) return "repeats";
    app.delete(found[0]);
    return "done";
}`;

/** @type {Record<string, string>} */
const REASONS = {
    calendar: "Calendar has no calendar by that name, or more than one.",
    readonly: "That calendar can't be changed.",
    several: "Several events match it. Open it in Calendar instead.",
    missing: "Calendar doesn't list it as a single event; it may repeat. Open it in Calendar instead.",
    repeats: "It repeats, and this would delete every one. Open it in Calendar instead.",
};

/**
 * `osascript`'s arguments for `script` on one event.
 * @param {string} script @param {{ id: string, title: string }} calendar @param {{ title: string, start: number, end: number }} e
 */
function args(script, calendar, e) {
    return ["-l", "JavaScript", "-e", script, calendar.id, calendar.title, e.title, String(e.start), String(e.end)];
}

/** What went wrong, or undefined. @param {{ status: number, stdout: string, stderr: string }} ran */
function problem(ran) {
    if (ran.status === 0) return ran.stdout.trim() === "done" ? undefined : REASONS[ran.stdout.trim()] || "Calendar gave no answer.";
    if (/-1743|not authori[sz]ed/i.test(ran.stderr)) return "Allow Blood Type to control Calendar in System Settings → Privacy & Security → Automation.";
    return ran.stderr.trim().split("\n").pop() || "Calendar didn't do it.";
}

module.exports = { BLOCK, DELETE, args, problem };
