// Travel: a flight's status and directions, opened in the browser. Live flight and traffic data
// has no free source whose terms allow it here, so nothing is looked up.

const plugin = require("@bloodtype/plugin");
const { flightUrl, directionsUrl, MODES } = require("./links");

module.exports = plugin.defineLauncher((ctx) => {
    const Open = ctx.GetService("Open");
    const Toast = ctx.GetService("Toast");

    ctx.AddCommand({
        id: "flight",
        title: "Track Flight",
        subtitle: "FlightAware",
        icon: { symbol: "plane" },
        keywords: ["flight"],
        arguments: [{ name: "flight", placeholder: "BA1444", required: true }],
        async run(props) {
            const url = flightUrl(props.arguments.flight);
            if (!url) {
                Toast.Show({ style: "failure", title: "Not a flight number", message: "An airline's code and a number, like BA1444" });
                return undefined;
            }
            await Open.Url(url);
            return { close: true };
        },
    });

    ctx.AddCommand({
        id: "directions",
        title: "Get Directions",
        subtitle: "Google Maps",
        icon: { symbol: "route" },
        keywords: ["directions", "travel time", "route"],
        arguments: [
            { name: "to", placeholder: "To", required: true },
            { name: "from", placeholder: "From (here)" },
            { name: "mode", placeholder: "By", type: "dropdown", data: MODES },
        ],
        async run(props) {
            const { to, from, mode } = props.arguments;
            await Open.Url(directionsUrl(to, from, mode));
            return { close: true };
        },
    });
});
