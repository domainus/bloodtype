--!strict
-- A local module, loaded with `require("@self/greet")`.

local greet = {}

function greet.message(name: string): string
    return `Hello from {name}!`
end

return greet
