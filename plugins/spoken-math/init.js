// Spoken math: calculator phrases that aren't operators. The spoken operators themselves
// (plus, times, divided by, squared, to the power of, ...) are core spellings in rycast-calc,
// so they keep normal precedence (docs/calculator.md). Everything here is AddCalc data.

const plugin = require("@bloodtype/plugin");

module.exports = plugin.defineLauncher((ctx) => {
    ctx.AddCalc({
        id: "spoken-math",
        names: [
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

            // Lists.
            { pattern: "average of {xs:List}", body: "average(xs)" },
            { pattern: "mean of {xs:List}", body: "average(xs)" },
            { pattern: "sum of {xs:List}", body: "sum(xs)" },

            // Proportions: 6 is to 600 as 8 is to what -> 800.
            { pattern: "{a:Any} is to {b:Any} as {c:Any} is to what", body: "b / a * c" },
        ],
    });
});
