// Units: the units the calculator core leaves out (US customary length, mass and volume, area,
// speed, data rates, energy, pressure, a few extras) and the phrases that read naturally with them.
// Pure ctx.AddCalc data (docs/calculator.md): nothing here runs while the user types.
//
// Definitions are the exact legal ones (NIST Handbook 44, Appendix C): 1 in = 2.54 cm,
// 1 lb = 0.45359237 kg, 1 gal = 231 in^3, standard gravity 9.80665 m/s^2. Volumes are US
// customary, not imperial. This plugin owns `cup`: other plugins must not define it.

const plugin = require("@bloodtype/plugin");

/**
 * A unit name with its spellings.
 * @param {string} name
 * @param {string} value
 * @param {string[]} [aliases]
 * @param {"Si" | "Binary"} [prefixes]
 * @returns {CalcName}
 */
function unit(name, value, aliases, prefixes) {
    /** @type {CalcName} */
    const n = { name, kind: "Unit", value };
    if (aliases) n.aliases = aliases;
    if (prefixes) n.prefixes = prefixes;
    return n;
}

/**
 * @param {string} name
 * @param {string} value
 * @returns {CalcName}
 */
function value(name, value) {
    return { name, kind: "Value", value };
}

// US customary length, mass and volume, and area.
const CUSTOMARY = [
    unit("in", "2.54 cm", ["inch", "inches"]),
    unit("ft", "12 in", ["foot", "feet"]),
    unit("yd", "3 ft", ["yard", "yards"]),
    unit("mi", "5280 ft", ["mile", "miles"]),
    unit("nmi", "1852 m", ["nautical_mile", "nautical_miles"]),

    unit("lb", "453.59237 g", ["lbs", "pound", "pounds"]),
    unit("oz", "lb / 16", ["ounce", "ounces"]),
    unit("st", "14 lb", ["stone", "stones"]),
    unit("ton", "2000 lb", ["tons"]),
    unit("tonne", "1000 kg", ["tonnes", "t"]),

    unit("gal", "231 in^3", ["gallon", "gallons"]),
    unit("qt", "gal / 4", ["quart", "quarts"]),
    unit("pt", "qt / 2", ["pint", "pints"]),
    unit("cup", "pt / 2", ["cups"]),
    unit("floz", "cup / 8", ["fl_oz"]),
    unit("tbsp", "floz / 2", ["tbsps", "tablespoon", "tablespoons"]),
    unit("tsp", "tbsp / 3", ["tsps", "teaspoon", "teaspoons"]),

    unit("sqft", "ft^2"),
    unit("sqmi", "mi^2"),
    unit("acre", "43560 ft^2", ["acres"]),
    unit("ha", "10000 m^2", ["hectare", "hectares"]),
];

// Rates, energy, pressure, time and constants.
const EXTRA = [
    unit("mph", "mi / h"),
    unit("kn", "nmi / h", ["knot", "knots"]),
    unit("bps", "bit / s", [], "Si"),

    unit("cal", "4.184 J", ["calorie", "calories"], "Si"),
    unit("Wh", "W h", [], "Si"),
    unit("lbf", "lb * 9.80665 m / s^2"),
    unit("psi", "lbf / in^2"),
    unit("bar", "100000 Pa", ["bars"], "Si"),
    unit("atm", "101325 Pa"),
    unit("hp", "550 ft * lbf / s", ["horsepower"]),

    unit("fortnight", "period(0, 14)", ["fortnights"]),

    value("speed_of_light", "299792458 m / s"),
    value("flour_density", "0.507 g / ml"),
];

/** @type {CalcPhrase[]} */
const PHRASES = [
    // `in` is a synonym for `to` between quantities ("5 ft in m"). The dates plugin reads
    // `{Moment} in {Zone}`; the hole types keep the two apart.
    { pattern: "{x:Quantity} in {u:Quantity}", body: "x to u" },
    { pattern: "{x:Number} fl oz", body: "x floz" },
    // Heights and weights said in two units: "6 ft 2 in", "7 lb 4 oz".
    { pattern: "{a:Number} ft {b:Number} in", body: "a ft + b in" },
    { pattern: "{a:Number} lb {b:Number} oz", body: "a lb + b oz" },
    { pattern: "speed of light", body: "speed_of_light" },
    { pattern: "transfer {size:Quantity} at {rate:Quantity}", body: "size / rate" },
    { pattern: "{v:Quantity} of flour in {u:Quantity}", body: "v * flour_density to u" },
];

module.exports = plugin.defineLauncher((ctx) => {
    ctx.AddCalc({ id: "customary", names: CUSTOMARY });
    ctx.AddCalc({ id: "extra", names: EXTRA, phrases: PHRASES });
});
