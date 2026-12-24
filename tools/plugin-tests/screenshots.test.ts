import { expect, test } from "bun:test";
import s from "../../plugins/screenshots/shots.js";

const now = new Date(Date.UTC(2026, 11, 24, 12)); // A Thursday.
const at = (m: number, d: number, h = 9) => Date.UTC(2026, m - 1, d, h);
const shot = (name: string, t: number) => ({ path: `/s/${name}`, name, at: t });
const shots = [shot("Login page.png", at(12, 24)), shot("b.png", at(12, 23)), shot("c.png", at(12, 15)), shot("d.png", at(11, 2))];
const index = { "/s/b.png": [at(12, 23), "invoice number 42"], "/s/c.png": [at(12, 15), "login today"] } as any;
const found = (q: string) => s.search(shots, q, index, now).map((x: any) => x.name);

test("where screenshots are", () => {
    expect(s.readPlaces("2026-12-24T12:00:00\n/Users/me\n~/Pictures/Shots/\n", true)).toEqual({ now: now.getTime(), home: "/Users/me", folders: ["/Users/me/Pictures/Shots"] });
    expect(s.readPlaces("2026-12-24T12:00:00\n/Users/me\n", true).folders).toEqual(["/Users/me/Desktop"]);
    expect(s.readPlaces("2026-12-24T12:00:00\n/home/me\n/home/me/Bilder\nimageSaveLocation[$e]=file://$HOME/My%20Shots/\nvideoSaveLocation=file:///home/me/Videos\n", false).folders).toEqual(["/home/me/My Shots", "/home/me/Bilder/Screenshots", "/home/me/Bilder"]);
    expect(s.lists(["/a/Screenshots", "/a"], [], false)[1].args[0]).toBe("/a/Screenshots");
});

test("times read newest first", () => {
    expect(s.readTimes("2026-12-24 09:00:00\t/s/a b.png\nstat: no\n2026-12-24 10:00:00.123 -0700\t/s/c.png\n")).toEqual([{ path: "/s/c.png", name: "c.png", at: at(12, 24, 10) }, { path: "/s/a b.png", name: "a b.png", at: at(12, 24, 9) }] as any);
});

test("days in words", () => {
    const span = (t: string) => { const d = s.days(t, now); return d && d.map((x: number) => new Date(x).toUTCString().slice(5, 11)); };
    expect(span("yesterday")).toEqual(["23 Dec", "24 Dec"]);
    expect(span("last week")).toEqual(["14 Dec", "21 Dec"]);
    expect(span("last 7 days")).toEqual(["18 Dec", "25 Dec"]);
    expect(span("3 days ago")).toEqual(["21 Dec", "22 Dec"]);
    expect(span("november")).toEqual(["01 Nov", "01 Dec"]);
    expect(span("2026-12-02")).toEqual(["02 Dec", "03 Dec"]);
    expect(span("dec 5")).toEqual(["05 Dec", "06 Dec"]);
    for (const t of ["login", "maybe", "2026", ""]) expect(s.days(t, now)).toBeUndefined();
});

test("a query looks at names, text and dates", () => {
    expect(found("login")).toEqual(["Login page.png", "c.png"]);
    expect(found("name:login")).toEqual(["Login page.png"]);
    expect(found("text:number invoice")).toEqual(["b.png"]);
    expect(found("today")).toEqual(["Login page.png", "c.png"]);
    expect(found("date:today")).toEqual(["Login page.png"]);
    expect(found("text:invoice date:yesterday")).toEqual(["b.png"]);
    expect(found("text:invoice date:today")).toEqual([]);
    expect(found("date:nonsense")).toEqual([]);
});

test("the index keeps each word once and forgets what is gone", () => {
    expect(s.compact("Pay\npay  NOW now later")).toBe("pay now later");
    expect(s.unread(shots, index).map((x: any) => x.name)).toEqual(["Login page.png", "d.png"]);
    expect(Object.keys(s.pruned({ ...index, "/gone": [1, ""] }, shots))).toEqual(["/s/b.png", "/s/c.png"]);
    expect([s.heading(at(12, 21), now), s.heading(at(12, 15), now), s.heading(at(11, 2), now), s.when(at(12, 24))]).toEqual(["This Week", "Last Week", "November 2026", "Dec 24, 09:00"]);
});
