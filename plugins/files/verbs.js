// What can be done with a file beyond opening it: a terminal in its folder, a copy beside it, and
// macOS's share services. Every script is fixed; paths are its arguments.

/** The folder `path` is in, or `path` itself when it is one. @param {string} path @param {boolean} folder */
const folderAt = (path, folder) => (folder ? path : path.slice(0, path.lastIndexOf("/")) || "/");

/** `$1` is the folder and `$2` the program the user chose, if any. Each terminal names its folder option its own way. */
const LINUX_TERMINAL = `cd -- "$1" || exit 1
for t in "$2" xdg-terminal-exec konsole ptyxis gnome-terminal kitty alacritty foot wezterm xterm; do
  [ -n "$t" ] && command -v "$t" >/dev/null 2>&1 || continue
  case "$t" in
    konsole) set -- --workdir "$1" ;;
    ptyxis) set -- --new-window --working-directory "$1" ;;
    gnome-terminal) set -- --working-directory "$1" ;;
    *) set -- ;;
  esac
  nohup "$t" "$@" >/dev/null 2>&1 &
  exit 0
done
exit 127`;

/** @param {string} folder @param {string} app the terminal the user chose, or "" @param {boolean} mac */
function terminal(folder, app, mac) {
    return mac ? { program: "/usr/bin/open", args: ["-a", app || "Terminal", folder] } : { program: "/bin/sh", args: ["-c", LINUX_TERMINAL, "sh", folder, app] };
}

/** Copies `$1` to `$2 copy$3`, `$2 copy 2$3` and so on, whichever is free, and says where. On APFS and Btrfs
 * the copy shares its blocks, so a large file takes no time. */
const COPY = `to="$2 copy$3"; i=2
while [ -e "$to" ] || [ -L "$to" ]; do to="$2 copy $i$3"; i=$((i+1)); done
if [ "$4" = mac ]; then cp -cRp -- "$1" "$to" 2>/dev/null || cp -Rp -- "$1" "$to"; else cp -a --reflink=auto -- "$1" "$to"; fi && printf %s "$to"`;

/** @param {string} path @param {boolean} folder @param {boolean} mac */
function duplicate(path, folder, mac) {
    const name = path.slice(path.lastIndexOf("/") + 1);
    // An app or another bundle is a folder with an ending; a dotfile has none.
    const dot = folder && !/\.(app|bundle|framework|pages|numbers|key|rtfd|xcodeproj)$/i.test(name) ? 0 : name.lastIndexOf(".");
    const ending = dot > 0 ? name.slice(dot) : "";
    return { program: "/bin/sh", args: ["-c", COPY, "sh", path, path.slice(0, path.length - ending.length), ending, mac ? "mac" : "linux"] };
}

/** The share services macOS offers for the file `argv[0]`, one title a line. */
const LIST = `ObjC.import('AppKit');
function run(argv) {
    const all = $.NSSharingService.sharingServicesForItems($([$.NSURL.fileURLWithPath(argv[0])])), out = [];
    for (let i = 0; i < all.count; i++) out.push(ObjC.unwrap(all.objectAtIndex(i).title));
    return out.join('\\n');
}`;

/** Shares the file `argv[0]` through the service called `argv[1]`, and stays until that is done. */
const SHARE = `ObjC.import('AppKit');
function run(argv) {
    const items = $([$.NSURL.fileURLWithPath(argv[0])]), all = $.NSSharingService.sharingServicesForItems(items), app = $.NSApplication.sharedApplication;
    ObjC.registerSubclass({ name: 'BloodTypeShared', protocols: ['NSSharingServiceDelegate'], methods: {
        'sharingService:didShareItems:': { types: ['void', ['id', 'id']], implementation: () => app.terminate(null) },
        'sharingService:didFailToShareItems:error:': { types: ['void', ['id', 'id', 'id']], implementation: () => app.terminate(null) },
    } });
    app.setActivationPolicy($.NSApplicationActivationPolicyAccessory);
    for (let i = 0; i < all.count; i++) {
        const one = all.objectAtIndex(i);
        if (ObjC.unwrap(one.title) !== argv[1]) continue;
        const told = $.BloodTypeShared.alloc.init;
        one.delegate = told;
        app.activateIgnoringOtherApps(true);
        one.performWithItems(items);
        app.run;
        return '';
    }
    throw new Error('That is not offered any more');
}`;

/** @param {string} path */
const services = (path) => ({ program: "/usr/bin/osascript", args: ["-l", "JavaScript", "-e", LIST, path] });

/** Left running: the sharing window may stay open for as long as the user likes. @param {string} path @param {string} title */
const share = (path, title) => ({ program: "/bin/sh", args: ["-c", 'nohup /usr/bin/osascript -l JavaScript -e "$1" "$2" "$3" >/dev/null 2>&1 &', "sh", SHARE, path, title] });

module.exports = { folderAt, terminal, duplicate, services, share };
