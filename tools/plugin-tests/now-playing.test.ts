import { expect, test } from "bun:test";
const p = require("../../plugins/now-playing/players.js");

test("a Mac player's answer", () => {
    expect(p.readMac("\n")).toBeNull();
    const t = p.readMac(JSON.stringify({ player: "Spotify", playing: true, title: "A", artist: "B", position: 30, length: 120, art: "https://i.scdn.co/x" }));
    expect(t.progress).toBe(0.25);
    expect(t.art.url).toBe("https://i.scdn.co/x");
    expect(p.readMac(JSON.stringify({ player: "Music", playing: false, title: "A", artist: "", position: 0, length: 0 })).progress).toBeUndefined();
});

test("a player's name is an argument, never part of the script", () => {
    const args = p.macArgs('x"); evil("', "next");
    expect(args.slice(-2)).toEqual(['x"); evil("', "next"]);
    expect(args[3]).not.toContain("evil");
});

test("MPRIS: what plays comes before what is paused", () => {
    expect(p.readList('{"type":"as","data":[["org.freedesktop.DBus",":1.2","org.mpris.MediaPlayer2.vlc"]]}')).toEqual(["org.mpris.MediaPlayer2.vlc"]);
    const answer = (status: string, more = {}) => JSON.stringify({ type: "a{sv}", data: [{ PlaybackStatus: { type: "s", data: status }, Position: { type: "x", data: 5e6 }, Metadata: { type: "a{sv}", data: { "xesam:title": { type: "s", data: status }, "xesam:artist": { type: "as", data: ["A", "B"] }, "mpris:length": { type: "x", data: 2e7 }, ...more } } }] });
    const paused = p.readTrack("a", answer("Paused"));
    const playing = p.readTrack("b", answer("Playing", { "mpris:artUrl": { type: "s", data: "file:///tmp/a%20b.png" } }));
    expect(playing).toEqual({ player: "b", playing: true, title: "Playing", artist: "A, B", art: { file: "/tmp/a b.png" }, progress: 0.25 });
    expect(p.best([paused, null, playing]).player).toBe("b");
    expect(p.best([null, paused]).player).toBe("a");
    expect(p.best([])).toBeNull();
    expect(p.readTrack("c", answer("Stopped"))).toBeNull();
});
