// Small wrong answers the plugins used to give.
import { expect, test } from "bun:test";
import { runInNewContext } from "node:vm";
import { macArgs } from "../../plugins/now-playing/players.js";
import { fields, names, read } from "../../plugins/my-schedule/draft.js";
import { resolve } from "../../plugins/quicklinks/links.js";
import { days } from "../../plugins/screenshots/shots.js";

test("a player that may not be asked doesn't hide the other", () => {
  const script = macArgs()[3];
  const track = { name: () => "Song", artist: () => "Band", duration: () => 200_000, artworkUrl: () => "" };
  const refuse = () => { throw new Error("-1743"); };
  const music = { running: () => true, playerState: refuse };
  const spotify = { running: () => true, playerState: () => "playing", playerPosition: () => 1, currentTrack: track };
  const run = (other: object) => runInNewContext(`${script}; run([])`, { Application: (n: string) => (n === "Music" ? music : other) });
  expect(JSON.parse(run(spotify)).title).toBe("Song");
  expect(() => run({ running: () => false })).toThrow("-1743");
});

test("two calendars of one name are told apart", () => {
  const two = [{ id: "A", title: "Home", source: "iCloud" }, { id: "B", title: "Home", source: "iCloud" }] as any;
  const event = { id: "e", calendar: "B", title: "Lunch", start: 0, end: 3_600_000, allDay: false } as any;
  expect(names(two)).toEqual(["Home · iCloud", "Home · iCloud (2)"]);
  const values = Object.fromEntries(fields(two, event, {}, 0).map((f: any) => [f.id, f.value]));
  expect(read(values, two, event)).toEqual({ errors: {}, draft: { id: "e" } });
});

test("a day still to come this month was last year's", () => {
  const now = new Date(Date.UTC(2026, 11, 28));
  expect(days("dec 30", now)?.[0]).toBe(Date.UTC(2025, 11, 30));
  expect(days("dec 28", now)?.[0]).toBe(Date.UTC(2026, 11, 28));
  expect(days("dec", now)?.[0]).toBe(Date.UTC(2026, 11, 1));
});

test("a file link with a bare % opens the file of that name", () => {
  expect(resolve("file:///x/100%.txt")).toEqual({ kind: "path", target: "/x/100%.txt" });
  expect(resolve("file:///x/My%20File.txt")).toEqual({ kind: "path", target: "/x/My File.txt" });
});
