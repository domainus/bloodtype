// Finance: calculator phrases for money. Only `ctx.AddCalc` data (docs/calculator.md); no
// JavaScript runs while the user types.
//
// Answers stay in the currency typed: the core shows an answer in the first unit typed for its
// dimension, so `80 usd` in gives `usd` out. Rates are percents written as plain numbers
// (`5%` is the hole `{r:Number}` followed by the symbol `%`).

const plugin = require("@bloodtype/plugin");

module.exports = plugin.defineLauncher((ctx) => {
    ctx.AddCalc({
        id: "finance",
        names: [
            // `p` grown at `r`% a year for the period `t`, compounded `k` times a year.
            // `compound(1000 usd, 5, 10 years, 12)` is 1,647.01 usd.
            {
                name: "compound",
                kind: "Function",
                params: [
                    { name: "p", type: "Quantity" },
                    { name: "r", type: "Number" },
                    { name: "t", type: "Period" },
                    { name: "k", type: "Number" },
                ],
                body: "p * (1 + r / 100 / k) ^ (k * t / year)",
            },
            // The monthly payment that repays `p` at `r`% a year over the period `t` (a standard
            // amortized loan). At 0% it is just `p` over the months.
            {
                name: "loan_payment",
                kind: "Function",
                params: [
                    { name: "p", type: "Quantity" },
                    { name: "r", type: "Number" },
                    { name: "t", type: "Period" },
                ],
                body: "let k = t / month; let i = r / 100 / 12; if r == 0 then p / k else p * i / (1 - (1 + i) ^ -k)",
            },
        ],
        phrases: [
            // The total with the tip: `15% tip on 80 usd` is 92.00 usd.
            { pattern: "{p:Number} % tip on {x:Any}", body: "x * (1 + p / 100)" },
            // The tax a price already includes: `20% vat in 120` is 20.
            ...["vat", "gst", "tax"].map((w) => ({ pattern: `{p:Number} % ${w} in {x:Any}`, body: "x * p / (100 + p)" })),
            // One share of a bill: `90 usd split 3` (or `split 3 ways`) is 30.00 usd.
            { pattern: "{x:Any} split {n:Number}", body: "x / n" },
            { pattern: "{x:Any} split {n:Number} ways", body: "x / n" },
            // Compound interest: `1000 usd at 5% for 10 years compounded annually` is 1,628.89 usd.
            { pattern: "{p:Quantity} at {r:Number} % for {t:Period} compounded annually", body: "compound(p, r, t, 1)" },
            { pattern: "{p:Quantity} at {r:Number} % for {t:Period} compounded quarterly", body: "compound(p, r, t, 4)" },
            { pattern: "{p:Quantity} at {r:Number} % for {t:Period} compounded monthly", body: "compound(p, r, t, 12)" },
            // A loan's monthly payment: `200000 usd loan at 6% for 30 years` is 1,199.10 usd.
            { pattern: "{p:Quantity} loan at {r:Number} % for {t:Period}", body: "loan_payment(p, r, t)" },
        ],
    });
});
