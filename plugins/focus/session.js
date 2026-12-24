// A focus session as a state machine: pure, with the time handed in. `step` is the only way from one
// state to another; what has to happen in the world comes back as effects for init.js to do.

/** What a session keeps away (`block`), or the only things it lets through (`allow`).
 * @typedef {{ goal: string, mode: "block" | "allow", categories: string[], apps: App[], sites: string[] }} Setup */
/** `key` is the app's own id where the OS has one. @typedef {{ name: string, key?: string }} App */
/** `focused` is the time spent before the stretch now running. @typedef {{ setup: Setup, started: number, focused: number }} Session */
/** Something let through for a while: `app:<name>` or `site:<address>`. @typedef {{ what: string, until: number }} Pass */
/**
 * `ends` and `left` are null for a session with no limit. `by` says who paused it: a computer that
 * slept takes it up again itself. `until` is when a break ends, null for one with no end.
 * @typedef {{ phase: "idle" }
 *   | { phase: "running", session: Session, since: number, ends: number | null, passes: Pass[] }
 *   | { phase: "paused", session: Session, left: number | null, by: "user" | "sleep", until: number | null }} State
 */
/**
 * @typedef {{ on: "start", setup: Setup, minutes: number | null }
 *   | { on: "pause", minutes: number | null }
 *   | { on: "resume" } | { on: "complete" } | { on: "tick" } | { on: "sleep" } | { on: "wake" }
 *   | { on: "extend", minutes: number }
 *   | { on: "edit", setup: Setup }
 *   | { on: "pass", what: string, minutes: number }} Event
 */
/** @typedef {{ goal: string, started: number, ended: number, focused: number, finished: boolean }} Record A session that is over. */
/** `enforce`: the rules changed or came back, so look at what is open now. `over`: the session ended, by itself (`finished`) or not. `back`: a break ended.
 * @typedef {{ do: "enforce" } | { do: "over", record: Record } | { do: "back" }} Effect */

const MINUTE = 60000;
// Raycast's limit.
const LONGEST = 24 * 60 * MINUTE;

/** @type {State} */
const IDLE = { phase: "idle" };

/** @param {number} minutes */
const ms = (minutes) => Math.min(LONGEST, Math.max(0, minutes) * MINUTE);

/** @param {State} s @param {number} at @returns {number} Time spent focused, breaks left out. */
function focused(s, at) {
    if (s.phase === "idle") return 0;
    return s.session.focused + (s.phase === "running" ? Math.max(0, at - s.since) : 0);
}

/** What is left, null without a limit. @param {State} s @param {number} now @returns {number | null} */
function left(s, now) {
    if (s.phase === "running") return s.ends === null ? null : Math.max(0, s.ends - now);
    return s.phase === "paused" ? s.left : 0;
}

/** @param {State} s @param {number} at @param {boolean} finished @returns {[State, Effect[]]} */
function over(s, at, finished) {
    if (s.phase === "idle") return [s, []];
    return [IDLE, [{ do: "over", record: { goal: s.session.setup.goal, started: s.session.started, ended: at, focused: focused(s, at), finished } }]];
}

/** @param {State} s @param {number} now @param {"user" | "sleep"} by @param {number | null} minutes @returns {State} */
function paused(s, now, by, minutes) {
    if (s.phase !== "running") return s;
    return { phase: "paused", session: { ...s.session, focused: focused(s, now) }, left: left(s, now), by, until: minutes === null ? null : now + ms(minutes) };
}

/** @param {State} s @param {number} now @returns {State} */
function resumed(s, now) {
    if (s.phase !== "paused") return s;
    return { phase: "running", session: s.session, since: now, ends: s.left === null ? null : now + s.left, passes: [] };
}

/** An event that means nothing in a state leaves it as it is.
 * @param {State} s @param {Event} e @param {number} now @returns {[State, Effect[]]} */
function step(s, e, now) {
    // Time first: a session that ended while Blood Type was quit, or asleep, ended then and not now.
    if (s.phase === "running" && s.ends !== null && s.ends <= now) {
        const [idle, effects] = over(s, s.ends, true);
        if (e.on !== "start") return [idle, effects];
        const [next, more] = step(idle, e, now);
        return [next, [...effects, ...more]];
    }
    switch (e.on) {
        case "start": {
            const [, effects] = over(s, now, false);
            const session = { setup: e.setup, started: now, focused: 0 };
            return [{ phase: "running", session, since: now, ends: e.minutes === null ? null : now + ms(e.minutes), passes: [] }, [...effects, { do: "enforce" }]];
        }
        case "complete":
            return over(s, now, false);
        case "pause":
            // A break can be given another length while it lasts.
            if (s.phase === "paused") return [{ ...s, by: "user", until: e.minutes === null ? null : now + ms(e.minutes) }, []];
            return [paused(s, now, "user", e.minutes), []];
        case "resume":
            return s.phase === "paused" ? [resumed(s, now), [{ do: "enforce" }]] : [s, []];
        case "sleep":
            return [paused(s, now, "sleep", null), []];
        case "wake":
            return s.phase === "paused" && s.by === "sleep" ? [resumed(s, now), [{ do: "enforce" }]] : [s, []];
        case "extend":
            if (s.phase === "running" && s.ends !== null) return [{ ...s, ends: Math.min(now + LONGEST, s.ends + ms(e.minutes)) }, []];
            if (s.phase === "paused" && s.left !== null) return [{ ...s, left: Math.min(LONGEST, s.left + ms(e.minutes)) }, []];
            return [s, []];
        case "edit":
            if (s.phase === "idle") return [s, []];
            return [{ ...s, session: { ...s.session, setup: e.setup } }, s.phase === "running" ? [{ do: "enforce" }] : []];
        case "pass":
            if (s.phase !== "running") return [s, []];
            return [{ ...s, passes: [...s.passes.filter((p) => p.what !== e.what), { what: e.what, until: now + ms(e.minutes) }] }, []];
        case "tick": {
            if (s.phase === "paused" && s.until !== null && s.until <= now) return [resumed(s, now), [{ do: "back" }, { do: "enforce" }]];
            if (s.phase !== "running" || !s.passes.some((p) => p.until <= now)) return [s, []];
            return [{ ...s, passes: s.passes.filter((p) => p.until > now) }, [{ do: "enforce" }]];
        }
    }
}

/** When `tick` next has something to do, null for never. @param {State} s @returns {number | null} */
function next(s) {
    if (s.phase === "paused") return s.until;
    if (s.phase === "idle") return null;
    const times = s.passes.map((p) => p.until);
    if (s.ends !== null) times.push(s.ends);
    return times.length ? Math.min(...times) : null;
}

/** A length as typed: `25`, `1h 30m`, `1.5 hours`, `until 16:30`, `until 4:30pm`; nothing is no limit.
 * @param {string} text @param {Date} now @returns {number | null | undefined} Minutes, null without a limit, `undefined` when it doesn't read. */
function minutes(text, now) {
    const t = text.trim().toLowerCase();
    if (!t || t === "no limit") return null;
    /** @param {number} n */
    const good = (n) => (n > 0 && n * MINUTE <= LONGEST ? n : undefined);
    const at = /^(?:until|till|to)\s+(\d{1,2})(?::(\d\d))?\s*(am|pm)?$/.exec(t);
    if (at) {
        let h = Number(at[1]);
        const m = Number(at[2] || 0);
        if (h > 23 || m > 59 || (at[3] && (h < 1 || h > 12))) return undefined;
        if (at[3]) h = (h % 12) + (at[3] === "pm" ? 12 : 0);
        const end = new Date(now.getTime());
        end.setHours(h, m, 0, 0);
        if (end.getTime() <= now.getTime()) end.setDate(end.getDate() + 1);
        return good((end.getTime() - now.getTime()) / MINUTE);
    }
    const plain = /^(\d+(?:\.\d+)?)$/.exec(t);
    if (plain) return good(Number(plain[1]));
    const m = /^(?:(\d+(?:\.\d+)?)\s*h(?:(?:ou)?rs?)?)?\s*(?:(\d+(?:\.\d+)?)\s*(?:m(?:in(?:ute)?s?)?)?)?$/.exec(t);
    return m && (m[1] || m[2]) ? good(Number(m[1] || 0) * 60 + Number(m[2] || 0)) : undefined;
}

/** `25 min`, `1 h 5 min`; the minute under way counts. @param {number} time */
function span(time) {
    const all = Math.max(1, Math.ceil(time / MINUTE)), h = Math.floor(all / 60), m = all % 60;
    return [h ? `${h} h` : "", m || !h ? `${m} min` : ""].filter(Boolean).join(" ");
}

module.exports = { IDLE, step, next, left, focused, minutes, span, MINUTE };
