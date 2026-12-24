// The toolbar button's menu: whether Blood Type is connected, and in Firefox the access to websites, which it
// leaves to the user.
"use strict";

const api = globalThis.browser ?? globalThis.chrome;
const SITES = { origins: ["http://*/*", "https://*/*"] };

/** @param {{ host: boolean, app: boolean, on: boolean }} s @returns {[string, string]} */
function words(s) {
    if (!s.host) return ["Not connected", "In Blood Type, run “Connect a Browser” and pick this browser. Then open this menu again."];
    if (!s.app) return ["Blood Type isn't running", "Start it, and this browser connects by itself."];
    if (!s.on) return ["Connected, and off", "Blood Type can't use any page. Turn it on in “Connect a Browser”."];
    return ["Connected", "Blood Type asks you before it reads or uses a page, and shows a bar in the tabs it uses."];
}

async function show() {
    const [title, text] = words(await api.runtime.sendMessage({ ask: "state" }));
    document.getElementById("title").textContent = title;
    document.getElementById("text").textContent = text;
    document.getElementById("allow").hidden = await api.permissions.contains(SITES);
}

if (typeof module !== "undefined") module.exports = { words };
else {
    document.getElementById("allow").addEventListener("click", async () => { await api.permissions.request(SITES); void show(); });
    void show();
}
