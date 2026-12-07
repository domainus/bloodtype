// A local module, loaded with `require("./greet")` (or `require("@self/greet")`).

/** @param {string} name */
function message(name) {
    return `Hello from ${name}!`;
}

module.exports = { message };
