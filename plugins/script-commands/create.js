// The files Create Script Command writes: pure.

/** @typedef {{ extension: string, start: string, comment: string, body: (argument: boolean) => string, mac?: boolean }} Language */

/** @type {Record<string, Language>} */
const LANGUAGES = {
    "Bash": { extension: "sh", start: "#!/bin/bash", comment: "#", body: (a) => (a ? 'echo "Hello, $1!"' : 'echo "Hello!"') },
    "Zsh": { extension: "zsh", start: "#!/bin/zsh", comment: "#", body: (a) => (a ? 'echo "Hello, $1!"' : 'echo "Hello!"') },
    "Python": { extension: "py", start: "#!/usr/bin/env python3", comment: "#", body: (a) => (a ? 'import sys\n\nprint(f"Hello, {sys.argv[1]}!")' : 'print("Hello!")') },
    "Ruby": { extension: "rb", start: "#!/usr/bin/env ruby", comment: "#", body: (a) => (a ? 'puts "Hello, #{ARGV[0]}!"' : 'puts "Hello!"') },
    "Node.js": { extension: "js", start: "#!/usr/bin/env node", comment: "//", body: (a) => (a ? "console.log(`Hello, ${process.argv[2]}!`);" : 'console.log("Hello!");') },
    "Swift": { extension: "swift", start: "#!/usr/bin/swift", comment: "//", body: (a) => (a ? 'print("Hello, \\(CommandLine.arguments[1])!")' : 'print("Hello!")'), mac: true },
    "AppleScript": { extension: "applescript", start: "#!/usr/bin/osascript", comment: "#", body: (a) => (a ? 'on run argv\n\treturn "Hello, " & item 1 of argv & "!"\nend run' : 'return "Hello!"'), mac: true },
    "PHP": { extension: "php", start: "#!/usr/bin/env php\n<?php", comment: "//", body: (a) => (a ? 'echo "Hello, {$argv[1]}!\\n";' : 'echo "Hello!\\n";') },
};

/** Mode names as the form lists them. @type {Record<string, import("./script").Mode>} */
const MODES = { "Full Output": "fullOutput", "Compact": "compact", "Silent": "silent", "Inline": "inline" };

/** @param {"macos" | "linux"} platform */
const languages = (platform) => Object.keys(LANGUAGES).filter((l) => platform === "macos" || !LANGUAGES[l].mac);

/** `Say Hello` in Bash is `say-hello.sh`. @param {string} title @param {string} language */
function fileName(title, language) {
    const slug = title.normalize("NFKD").toLowerCase().replace(/[\u0300-\u036f]/g, "").replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "");
    return `${slug || "script"}.${LANGUAGES[language].extension}`;
}

/** @param {{ title: string, language: string, mode: string, pack: string, description: string, argument: string, confirm: boolean }} s */
function source(s) {
    const l = LANGUAGES[s.language], mode = MODES[s.mode] || "fullOutput";
    /** A value stays on its line, whatever was typed. @param {string} v */
    const line = (v) => v.replace(/\s+/g, " ").trim();
    /** @type {[string, string][]} */
    const meta = [["schemaVersion", "1"], ["title", line(s.title)], ["mode", mode]];
    if (mode === "inline") meta.push(["refreshTime", "1h"]);
    if (line(s.pack)) meta.push(["packageName", line(s.pack)]);
    if (line(s.description)) meta.push(["description", line(s.description)]);
    if (line(s.argument)) meta.push(["argument1", JSON.stringify({ type: "text", placeholder: line(s.argument) })]);
    if (s.confirm) meta.push(["needsConfirmation", "true"]);
    return `${l.start}\n\n${meta.map(([k, v]) => `${l.comment} @bloodtype.${k} ${v}`).join("\n")}\n\n${l.body(!!line(s.argument))}\n`;
}

// Writes its input to a new file and makes it executable. `noclobber` leaves a file that exists alone.
const WRITE = 'mkdir -p "${1%/*}" && set -C && cat > "$1" && chmod 755 "$1"';

module.exports = { LANGUAGES, MODES, languages, fileName, source, WRITE };
