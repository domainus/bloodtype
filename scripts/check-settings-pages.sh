#!/usr/bin/env bash
# Opens every System Settings page Blood Type knows, one at a time, and asks whether it was the right
# one: Apple changes these links between macOS versions and documents none. Takes a few minutes.
# Blood Type must be running. At the end the wrong ones are listed, and copied to paste elsewhere.
#   scripts/check-settings-pages.sh            every page, then one app's notification settings
#   scripts/check-settings-pages.sh privacy    only the pages with "privacy" in their id
set -euo pipefail

[ "$(uname)" = Darwin ] || { echo "check-settings-pages.sh: these pages are macOS's" >&2; exit 1; }
command -v bloodtype >/dev/null || { echo "check-settings-pages.sh: no bloodtype command on your PATH" >&2; exit 1; }

# "title<TAB>command", from `bloodtype actions`, whose columns are two spaces or more apart.
pages=$(bloodtype actions plugin:system-settings. | awk -F '  +' -v only="${1:-}" '$NF ~ /^plugin:/ && index($NF, only) { print $1 "\trun " $NF }')
if [ $# -eq 0 ]; then pages+=$'\n'"Notes, under Notifications"$'\t'"apps notifications app:com.apple.Notes"; fi
[ -n "$pages" ] || { echo "check-settings-pages.sh: no such pages (is Blood Type up to date?)" >&2; exit 1; }

total=$(wc -l <<<"$pages" | tr -d ' ')
echo "$total pages. After each one: ↵ if it's the right page, n if it isn't, s to skip, q to stop."
wrong=() n=0
while IFS=$'\t' read -r title command <&3; do
    n=$((n + 1))
    # Two words or three, none with a space in it.
    # shellcheck disable=SC2086
    if ! said=$(bloodtype $command 2>&1); then
        echo "$n/$total  $title: $said"
        wrong+=("$title ($said)")
        continue
    fi
    read -r -p "$n/$total  $title? " answer
    case $answer in
        n*) wrong+=("$title") ;;
        s*) wrong+=("$title (skipped)") ;;
        q*) n=$((n - 1)); break ;;
    esac
done 3<<<"$pages"

report="macOS $(sw_vers -productVersion), $n of $total pages checked"
if [ ${#wrong[@]} -eq 0 ]; then
    report+=": all right."
else
    report+=". Wrong:"
    for w in "${wrong[@]}"; do report+=$'\n'"- $w"; done
fi
printf '\n%s\n' "$report"
printf '%s' "$report" | pbcopy
echo "(copied)"
