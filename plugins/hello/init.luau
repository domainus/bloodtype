--!strict
-- The smallest Rycast plugin, and the template `scripts/new-feature.sh plugin <id>` copies:
-- one launcher command that writes a greeting to the log.

local plugin = require("@rycast/plugin")
local greet = require("@self/greet")

return plugin.defineLauncher(function(ctx)
    local Log = ctx:GetService("Log")

    ctx:AddCommand({
        id = "say-hello",
        title = "Say Hello",
        subtitle = "Hello plugin",
        keywords = { "greet", "wave" },
        run = function()
            Log:Info(greet.message("Rycast"))
        end,
    })
end)
