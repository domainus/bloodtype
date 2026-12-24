// Units: the units the calculator core leaves out (US customary length, mass and volume, area,
// speed, data rates, energy, pressure, pixels, musical notes, a few trades' own) and the phrases that
// read naturally with them. ctx.AddCalc data (docs/calculator.md): nothing here runs while the user
// types. This plugin owns `cup`: other plugins must not define it.

const plugin = require("@bloodtype/plugin");
const { CUSTOMARY, EXTRA, SPECIALIZED, LONG, NOTES, screen } = require("./tables");

/** @type {CalcPhrase[]} */
const PHRASES = [
    // `in` is a synonym for `to` between quantities ("5 ft in m"). The dates plugin reads
    // `{Moment} in {Zone}`; the hole types keep the two apart.
    { pattern: "{x:Quantity} in {u:Quantity}", body: "x to u" },
    { pattern: "{x:Number} fl oz", body: "x floz" },
    { pattern: "speed of light", body: "speed_of_light" },
    { pattern: "transfer {size:Quantity} at {rate:Quantity}", body: "timespan(size / rate)" },
    { pattern: "{v:Quantity} of flour in {u:Quantity}", body: "v * flour_density to u" },
    // Names of several words.
    ...["astronomical unit", "astronomical units"].map((pattern) => ({ pattern, body: "au" })),
    ...["light year", "light years"].map((pattern) => ({ pattern, body: "lightyear" })),
    ...["nautical mile", "nautical miles"].map((pattern) => ({ pattern, body: "nmi" })),
    ...["us legal cup", "us legal cups"].map((pattern) => ({ pattern, body: "legal_cup" })),
    // Decibels over a milliwatt are a scale, not a multiple, so not a unit.
    { pattern: "{x:Number} dbm", body: "10 ^ (x / 10) * W / 1000" },
    ...["in", "to"].map((w) => ({ pattern: `{p:Quantity} ${w} dbm`, body: 'text(round(10 * log(p / W * 1000), 0.01)) + " dBm"' })),
];

module.exports = plugin.defineLauncher((ctx) => {
    const Preferences = ctx.GetService("Preferences");
    ctx.AddPreference({ id: "rem", title: "Pixels in 1 rem or em", type: "text", default: "16", description: "For `2rem in px` in the calculator." });

    ctx.AddCalc({ id: "customary", names: CUSTOMARY });
    ctx.AddCalc({ id: "extra", names: EXTRA, phrases: PHRASES });
    ctx.AddCalc({ id: "specialized", names: SPECIALIZED });
    ctx.AddCalc({ id: "long", names: LONG });
    ctx.AddCalc({ id: "notes", names: NOTES });

    const addScreen = () => {
        const rem = Number(Preferences.Get("rem"));
        ctx.AddCalc(screen(rem > 0 && rem < 1e6 ? rem : 16));
    };
    addScreen();
    ctx.AddBackgroundTask({ id: "rem", on: "preferences", run: addScreen });
});
