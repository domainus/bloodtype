// Now Playing: a widget with the track that is playing, and its previous, play and next.
const plugin = require("@bloodtype/plugin");
const players = require("./players");

module.exports = plugin.defineLauncher((ctx) => {
    const Process = ctx.GetService("Process");
    const mac = ctx.GetService("Environment").Get().platform === "macos";

    /** @param {string} program @param {string[]} args */
    async function run(program, args) {
        const done = await Process.Run(program, args);
        if (done.status !== 0) throw new Error(done.stderr.trim() || `${program} failed`);
        return done.stdout;
    }

    /** @returns {Promise<import("./players").Track | null>} */
    async function current() {
        if (mac) return players.readMac(await run("osascript", players.macArgs()));
        const names = players.readList(await run("busctl", players.listArgs));
        // One that hangs or just quit doesn't hide the others.
        return players.best(await Promise.all(names.map((n) => run("busctl", players.trackArgs(n)).then((out) => players.readTrack(n, out)).catch(() => null))));
    }

    if (!ctx.AddWidget) return;
    ctx.AddWidget({
        id: "track",
        title: "Now Playing",
        description: mac ? "The track in Music or Spotify, with play and skip. macOS asks once to let Blood Type control them." : "The track in any player that speaks MPRIS, with play and skip.",
        icon: { symbol: "music" },
        every: 0,
        async render() {
            const t = await current();
            if (!t) return { subtitle: "Nothing is playing" };
            return {
                title: t.playing ? "Now Playing" : "Paused",
                value: t.title,
                subtitle: t.artist,
                image: t.art,
                progress: t.progress,
                actions: [
                    { id: `toggle ${t.player}`, title: t.playing ? "Pause" : "Play", icon: { symbol: t.playing ? "pause" : "play" } },
                    { id: `next ${t.player}`, title: "Next Track", icon: { symbol: "skip-forward" } },
                    { id: `previous ${t.player}`, title: "Previous Track", icon: { symbol: "skip-back" } },
                ],
            };
        },
        async onAction(action) {
            const cut = action.indexOf(" ");
            const control = /** @type {import("./players").Control} */ (action.slice(0, cut));
            const player = action.slice(cut + 1);
            await (mac ? run("osascript", players.macArgs(player, control)) : run("busctl", players.controlArgs(player, control)));
        },
    });
});
