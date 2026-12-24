// Percent: the calculator's percent phrases (docs/calculator.md). Pure data: `%` itself is a core
// unit (1/100), so `50 * 10%` is 5 without this plugin; these phrases add the shop-counter
// readings, the way Raycast's calculator reads them (`100 + 10%` is 110, not 100.1).

const plugin = require("@bloodtype/plugin");

module.exports = plugin.defineLauncher((ctx) => {
    ctx.AddCalc({
        id: "percent",
        phrases: [
            // Add or take away a share of the value itself: `100 + 10%` is 110, `19 m + 47%` is 27.93 m.
            { pattern: "{x:Any} + {n:Number} %", body: "x * (1 + n / 100)" },
            { pattern: "{x:Any} - {n:Number} %", body: "x * (1 - n / 100)" },
            // A share of a value: `52% of 900` is 468.
            { pattern: "{n:Number} % of {x:Any}", body: "x * n / 100" },
            // A discount and a markup: `20% off 80` is 64, `5% on 80` is 84.
            { pattern: "{n:Number} % off {x:Any}", body: "x * (1 - n / 100)" },
            { pattern: "{n:Number} % on {x:Any}", body: "x * (1 + n / 100)" },
            { pattern: "{n:Number} % decrease from {x:Any}", body: "x * (1 - n / 100)" },
            { pattern: "{n:Number} % increase from {x:Any}", body: "x * (1 + n / 100)" },
            // One value as a share of another: `750 m as % of 3 km` and `750 m is what % of 3 km` are 25%.
            { pattern: "{a:Quantity} as % of {b:Quantity}", body: "a / b to %" },
            { pattern: "{a:Quantity} is what % of {b:Quantity}", body: "a / b to %" },
            // A plain number as a percent: `1/8 is what %` is 12.5%.
            { pattern: "{a:Number} is what %", body: "a to %" },
            // The whole from a part: `30 is 20% of what` is 150.
            { pattern: "{a:Quantity} is {n:Number} % of what", body: "a * 100 / n" },
        ],
    });
});
