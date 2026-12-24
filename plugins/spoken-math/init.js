// Spoken math: calculator phrases that aren't operators. The spoken operators themselves
// (plus, times, divided by, squared, to the power of, ...) are core spellings in libs/calc,
// so they keep normal precedence (docs/calculator.md). Everything here is AddCalc data.

const plugin = require("@bloodtype/plugin");

/** @type {CalcParam[]} */
const X = [{ name: "x", type: "Number" }];

// The trigonometry the core leaves out. `sec` is a second, so its function is `sec_of`, which the
// calculator uses when `sec` is called.
const TRIG = {
    cot: "1 / tan(x)",
    csc: "1 / sin(x)",
    sec_of: "1 / cos(x)",
    acot: "pi / 2 - atan(x)",
    acsc: "asin(1 / x)",
    asec: "acos(1 / x)",
    sinh: "(exp(x) - exp(-x)) / 2",
    cosh: "(exp(x) + exp(-x)) / 2",
    tanh: "1 - 2 / (exp(2 * x) + 1)",
    coth: "1 / tanh(x)",
    csch: "1 / sinh(x)",
    sech: "1 / cosh(x)",
    asinh: "if x < 0 then -asinh(-x) else ln(x + sqrt(x ^ 2 + 1))",
    acosh: "ln(x + sqrt(x ^ 2 - 1))",
    atanh: "ln((1 + x) / (1 - x)) / 2",
    acoth: "atanh(1 / x)",
    acsch: "asinh(1 / x)",
    asech: "acosh(1 / x)",
};

// What "to nearest …" rounds to.
const NEAREST = { thousandth: "0.001", hundredth: "0.01", tenth: "0.1", integer: "1", "whole number": "1", ten: "10", hundred: "100", thousand: "1000" };

module.exports = plugin.defineLauncher((ctx) => {
    ctx.AddCalc({
        id: "spoken-math",
        names: [
            ...Object.keys(TRIG).map((name) => ({ name, kind: /** @type {const} */ ("Function"), params: X, body: TRIG[name] })),
            {
                name: "choose",
                kind: "Function",
                params: [{ name: "n", type: "Number" }, { name: "k", type: "Number" }],
                body: "reduce(range(1, k + 1), (acc, i) => acc * (n - k + i) / i, 1)",
            },
            {
                name: "factorial",
                kind: "Function",
                params: [{ name: "n", type: "Number" }],
                // range(1, n + 1) is empty for a negative n, so it would answer 1. A fraction
                // already fails in range.
                body: "if n < 0 then fail(\"no factorial below 0\") else reduce(range(1, n + 1), (acc, i) => acc * i, 1)",
            },
            {
                name: "average",
                kind: "Function",
                params: [{ name: "xs", type: "List" }],
                body: "sum(xs) / len(xs)",
            },
        ],
        phrases: [
            // Roots and powers.
            { pattern: "square root of {x:Any}", body: "sqrt(x)" },
            { pattern: "cube root of {x:Any}", body: "cbrt(x)" },
            { pattern: "{a:Any} power {b:Number}", body: "a ^ b" },
            { pattern: "reciprocal of {x:Any}", body: "1 / x" },

            // Halves and multiples.
            { pattern: "half of {x:Any}", body: "x / 2" },
            { pattern: "a third of {x:Any}", body: "x / 3" },
            { pattern: "a quarter of {x:Any}", body: "x / 4" },
            { pattern: "double {x:Any}", body: "x * 2" },
            { pattern: "twice {x:Any}", body: "x * 2" },
            { pattern: "triple {x:Any}", body: "x * 3" },

            // Whole-number questions.
            // is_prime is core (Miller-Rabin): trial division in the language was slow for big n.
            { pattern: "is {n:Number} prime", body: "is_prime(n)" },
            { pattern: "{n:Number} choose {k:Number}", body: "choose(n, k)" },
            { pattern: "{n:Number} factorial", body: "factorial(n)" },
            { pattern: "factorial of {n:Number}", body: "factorial(n)" },

            // Rounding, bases and fractions.
            ...Object.keys(NEAREST).flatMap((w) => ["nearest", "the nearest"].map((to) => ({ pattern: `{x:Number} to ${to} ${w}`, body: `round(x, ${NEAREST[w]})` }))),
            { pattern: "{n:Number} to base {b:Number}", body: "base(n, b)" },
            { pattern: "{n:Number} in base {b:Number}", body: "base(n, b)" },
            ...["in", "as"].map((w) => ({ pattern: `{n:Number} ${w} hex`, body: "hex(n)" })),
            { pattern: "{x:Number} as fraction", body: "mixed(x)" },
            { pattern: "{x:Number} as mixed", body: "mixed(x)" },
            { pattern: "{x:Number} as improper", body: "fraction(x)" },

            // Lists.
            { pattern: "average of {xs:List}", body: "average(xs)" },
            { pattern: "mean of {xs:List}", body: "average(xs)" },
            { pattern: "sum of {xs:List}", body: "sum(xs)" },

            // Proportions: 6 is to 600 as 8 is to what -> 800.
            { pattern: "{a:Any} is to {b:Any} as {c:Any} is to what", body: "b / a * c" },
        ],
    });
});
