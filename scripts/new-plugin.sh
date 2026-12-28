#!/usr/bin/env bash
# Starts a built-in plugin: plugins/<id>/ with its manifest and one command.
#   scripts/new-plugin.sh my-plugin ["My Plugin"]
set -euo pipefail
cd "$(dirname "$0")/.."

id=${1:?usage: scripts/new-plugin.sh <id> [title]}
[[ $id =~ ^[a-z][a-z0-9]*(-[a-z0-9]+)*$ ]] || { echo "new-plugin.sh: \"$id\" isn't lowercase kebab-case" >&2; exit 1; }
[ ! -e "plugins/$id" ] || { echo "new-plugin.sh: plugins/$id already exists" >&2; exit 1; }
title=${2:-$(echo "$id" | awk -F- '{ for (i = 1; i <= NF; i++) $i = toupper(substr($i, 1, 1)) substr($i, 2) } 1')}
contract=$(sed -n 's/^  "contract": "\(.*\)",$/\1/p' contract/contract.json)

mkdir "plugins/$id"
cat > "plugins/$id/plugin.toml" <<TOML
#:schema ../plugin.schema.json
id = "$id"
name = "$title"
version = "0.1.0"
contract = "$contract"
description = "$title"
entry = "init.js"
TOML
cat > "plugins/$id/init.js" <<JS
// $title.

const plugin = require("@bloodtype/plugin");

module.exports = plugin.defineLauncher((ctx) => {
    const Log = ctx.GetService("Log");

    ctx.AddCommand({
        id: "open",
        title: "$title",
        run() {
            Log.Info("$title ran");
        },
    });
});
JS
echo "created plugins/$id. Run build/bloodtype --resources resources to try it; Reload Extensions picks up edits."
