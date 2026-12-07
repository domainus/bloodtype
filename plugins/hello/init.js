// The smallest Rycast plugin, and the shape `scripts/new-feature.sh plugin <id>` creates: one
// launcher command that writes a greeting to the log.

const plugin = require("@rycast/plugin");
const greet = require("./greet");

module.exports = plugin.defineLauncher((ctx) => {
    const Log = ctx.GetService("Log");

    ctx.AddCommand({
        id: "say-hello",
        title: "Say Hello",
        subtitle: "Hello plugin",
        keywords: ["greet", "wave"],
        run() {
            Log.Info(greet.message("Rycast"));
        },
    });
});
