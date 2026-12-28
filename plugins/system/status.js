// How this computer does: its battery, memory and disk, read from what the system's own tools print.
// Pure: init.js runs them.

const MAC_POWER = ["/usr/bin/pmset", "-g", "batt"];
const MAC_USE = ["/bin/sh", "-c", "/usr/bin/vm_stat; echo ==; /usr/sbin/sysctl -n hw.memsize; echo ==; /bin/df -kP /System/Volumes/Data"];
// The computer's own battery first; a mouse's or a headset's says `Device`, and has a name.
const LINUX_POWER = ["/bin/sh", "-c", `for scope in System Device; do for b in /sys/class/power_supply/*; do
    [ "$(cat "$b/type" 2>/dev/null)" = Battery ] || continue
    s=$(cat "$b/scope" 2>/dev/null); [ "\${s:-System}" = $scope ] || continue
    c=$(cat "$b/capacity" 2>/dev/null) && [ -n "$c" ] && { echo "$c% $(cat "$b/status" 2>/dev/null)"; [ $scope = Device ] && cat "$b/model_name"; exit 0; }
done; done`];
const LINUX_USE = ["/bin/sh", "-c", 'cat /proc/meminfo; echo ==; echo ==; df -kP "$HOME"'];

/** @typedef {{ level: number, charging: boolean, plugged: boolean, left?: string, of?: string }} Battery `of`: the mouse or headset it is in. */
/** @typedef {{ memory?: number, free?: number, full?: number }} Use `memory` and `full` from 0 to 1, `free` in bytes. */

/** @param {string} text @returns {Battery | undefined} */
function battery(text) {
    const level = /(\d{1,3})%/.exec(text);
    if (!level) return undefined;
    const time = /(\d+):(\d\d) remaining/.exec(text);
    const minutes = time ? Number(time[1]) * 60 + Number(time[2]) : 0;
    const plugged = /AC Power|AC attached|Charging|Full/.test(text);
    const of = (text.trim().split("\n")[1] || "").trim();
    return {
        level: Math.min(100, Number(level[1])),
        charging: /; charging|; finishing charge|% Charging/.test(text),
        plugged,
        ...(of && !/remaining|present|InternalBattery/.test(of) ? { of } : {}),
        ...(minutes ? { left: minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min` } : {}),
    };
}

/** What apps, the system and the compressor hold, as Activity Monitor counts it. @param {string} text @param {number} all */
function macMemory(text, all) {
    const page = Number((/page size of (\d+)/.exec(text) || [])[1]);
    const n = (/** @type {string} */ name) => Number((new RegExp(`${name}:\\s+(\\d+)`).exec(text) || [])[1]);
    const used = (n("Anonymous pages") - n("Pages purgeable") + n("Pages wired down") + n("Pages occupied by compressor")) * page;
    return used / all;
}

/** @param {string} text */
function linuxMemory(text) {
    const n = (/** @type {string} */ name) => Number((new RegExp(`${name}:\\s+(\\d+)`).exec(text) || [])[1]);
    return 1 - n("MemAvailable") / n("MemTotal");
}

/** @param {string} text What the `USE` program printed. @param {boolean} mac @returns {Use} */
function use(text, mac) {
    const [memory = "", all = "", disk = ""] = text.split(/^==$/m);
    const used = mac ? macMemory(memory, Number(all)) : linuxMemory(memory);
    // The mount point may have spaces; the columns before it don't.
    const cols = (disk.trim().split("\n")[1] || "").split(/\s+/).map(Number);
    return {
        ...(used > 0 && used <= 1 ? { memory: used } : {}),
        ...(cols[3] >= 0 && cols[2] + cols[3] > 0 ? { free: cols[3] * 1024, full: cols[2] / (cols[2] + cols[3]) } : {}),
    };
}

/** "212 GB", as Finder counts. @param {number} bytes */
const size = (bytes) => (bytes >= 1e12 ? `${(bytes / 1e12).toFixed(1)} TB` : `${Math.round(bytes / 1e9)} GB`);

/** @param {Battery} b @returns {string} */
function power(b) {
    if (b.charging) return b.left ? `Charging · ${b.left} to full` : "Charging";
    if (b.plugged) return b.level >= 100 ? "Full" : "Plugged in";
    return b.left ? `${b.left} left` : b.of ? "Battery" : "On battery";
}

/** @param {Battery} b */
const sign = (b) => (b.charging ? "battery-charging" : b.level <= 20 ? "battery-low" : b.level <= 60 ? "battery-medium" : "battery-full");

/** @param {Battery | undefined} b @returns {Omit<WidgetData, "actions">} */
function batteryCard(b) {
    if (!b) return { subtitle: "This computer has no battery" };
    /** @type {ColorName | undefined} */
    const tint = b.plugged ? "green" : b.level <= 20 ? "red" : undefined;
    return { title: b.of, value: `${b.level}%`, subtitle: power(b), progress: b.level / 100, tint, image: { symbol: sign(b), tint: tint || "secondaryText" } };
}

/** @param {Use} u @returns {Omit<WidgetData, "actions">} */
function useCard(u) {
    const memory = u.memory === undefined ? "" : `${Math.round(u.memory * 100)}% of memory in use`;
    if (u.free === undefined) return { value: memory ? `${Math.round((u.memory || 0) * 100)}%` : "—", subtitle: memory ? "Memory in use" : "The system didn't say" };
    return { value: `${size(u.free)} free`, subtitle: memory, progress: u.full, tint: (u.full || 0) > 0.95 ? "red" : undefined };
}

module.exports = { MAC_POWER, MAC_USE, LINUX_POWER, LINUX_USE, battery, use, batteryCard, useCard, size };
