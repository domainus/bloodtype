// The programs behind a backup: `find`, `tar`, `cat`. Every script is fixed; paths are arguments
// and lists of files are input.

const a = require("./archive");

const FIND = '[ -d "$1" ] || exit 0; cd "$1" && find . -type f';
/** Copies the files listed on its input from `$1` to `$2`. */
const COPY = 'mkdir -p "$2" && cd "$1" && tar -cf - -T - | tar -xf - -C "$2"';
/** Packs `$1` into a new file in `$2` called `$3 <now>.tar.gz`, whole or not at all, and says where. */
const PACK = `umask 077; mkdir -p "$2" || exit 1
d=$(date '+%Y-%m-%d %H.%M'); f="$2/$3 $d.tar.gz"; i=2
while [ -e "$f" ]; do f="$2/$3 $d ($i).tar.gz"; i=$((i+1)); done
if tar --no-xattrs -czf "$f.partial" -C "$1" "$4" config data && tar -tzf "$f.partial" >/dev/null && mv "$f.partial" "$f"; then printf %s "$f"; else rm -f "$f.partial"; exit 1; fi`;
/** Unpacks the archive `$1` into the new folder `$2`. */
const UNPACK = 'umask 077; mkdir "$2" && tar --no-same-owner --no-same-permissions -xzf "$1" -C "$2"';
/** Anything in `$1` that is no plain file or folder, or a file with a second name. */
const ODD = 'find "$1" ! -type f ! -type d; find "$1" -type f -links +1';

/** @param {LauncherContext} ctx @param {{ config: string, data: string, support: string }} at */
function work(ctx, at) {
    const Process = ctx.GetService("Process");
    const env = ctx.GetService("Environment").Get();
    // macOS's tar would add a `._` file for each file's attributes.
    const quiet = { COPYFILE_DISABLE: "1" };

    /** @param {string} program @param {string[]} args @param {string} why @param {string} [stdin] */
    async function ok(program, args, why, stdin) {
        const r = await Process.Run(program, args, { stdin, env: quiet, timeout: 300 });
        if (r.status !== 0) throw new Error(`${why}${r.stderr.trim() ? ` (${r.stderr.trim().split("\n")[0]})` : ""}`);
        return r.stdout;
    }
    /** @param {string} script @param {string[]} args @param {string} why @param {string} [stdin] */
    const sh = (script, args, why, stdin) => ok("/bin/sh", ["-c", script, "sh", ...args], why, stdin);
    /** @param {string} folder */
    const files = async (folder) => a.listed(await sh(FIND, [folder], `Can't read ${folder}`));
    /** @param {string} from @param {string} to @param {string[]} which */
    async function copy(from, to, which) {
        if (!which.length) { await ok("mkdir", ["-p", to], "Can't write the backup"); return; }
        await sh(COPY, [from, to], "Can't copy the files", a.list(which));
        const missing = which.length - (await files(to)).length;
        if (missing > 0) throw new Error(`${missing} of ${which.length} files couldn't be copied`);
    }
    /** Runs `f` with a folder that is gone afterwards. @template T @param {(dir: string) => Promise<T>} f @returns {Promise<T>} */
    async function within(f) {
        const dir = (await ok("mktemp", ["-d", `${at.support}/work.XXXXXX`], "Can't make a folder to work in")).trim();
        try { return await f(dir); } finally { await Process.Run("rm", ["-rf", dir]); }
    }

    /** Writes a backup into `folder` and resolves with its path. @param {string} folder @param {string} name @param {boolean} clipboard */
    function pack(folder, name, clipboard) {
        return within(async (dir) => {
            const both = at.config !== at.data;
            const what = a.chosen(await files(at.config), both ? await files(at.data) : undefined, clipboard);
            await copy(at.config, `${dir}/config`, what.config);
            await copy(at.data, `${dir}/data`, what.data);
            const about = { version: env.bloodtypeVersion, platform: env.platform, made: Date.now(), clipboard, files: what.config.length + what.data.length };
            await sh('cat > "$1"', [`${dir}/${a.MANIFEST}`], "Can't write the backup", a.manifest(about));
            return { path: await sh(PACK, [dir, folder, name, a.MANIFEST], "Can't write the backup there"), files: about.files };
        });
    }

    /** Unpacks and checks `path`, then hands `f` where it is and what it holds.
     * @template T @param {string} path @param {(dir: string, holds: ReturnType<typeof a.restorable> & { about: ReturnType<typeof a.readManifest> }) => Promise<T>} f */
    function unpack(path, f) {
        return within(async (dir) => {
            // A copy, so what is checked is what is unpacked.
            const own = `${dir}/backup.tar.gz`;
            await ok("cp", ["--", path, own], "Can't read that file");
            const why = a.danger(await ok("tar", ["-tzf", own], "it isn't a Blood Type backup"), await ok("tar", ["-tvzf", own], "it isn't a Blood Type backup"));
            if (why) throw new Error(why);
            const out = `${dir}/out`;
            await sh(UNPACK, [own, out], "it is damaged");
            if ((await sh(ODD, [out], "it can't be checked")).trim()) throw new Error("it holds links or special files");
            const about = a.readManifest(await ok("cat", [`${out}/${a.MANIFEST}`], "it isn't a Blood Type backup"));
            const holds = a.restorable(await files(out));
            if (!holds.config.length && !holds.data.length) throw new Error("there is nothing in it to restore");
            return f(out, { ...holds, about });
        });
    }

    /** Leaves an unpacked backup where the app takes it from as it starts (`app/restore.blood`).
     * @param {string} out @param {ReturnType<typeof a.restorable>} holds */
    async function stage(out, holds) {
        const fresh = `${at.data}/restore.new`;
        await ok("rm", ["-rf", fresh, `${at.data}/restore`, `${at.data}/restore-failed`], "Can't make room for the restore");
        await copy(`${out}/config`, `${fresh}/config`, holds.config);
        await copy(`${out}/data`, `${fresh}/data`, holds.data);
        // Plugins out of a file ask for their permissions again.
        if (holds.plugins.length) await sh('cat > "$1"', [`${fresh}/data/grants.json`], "Can't prepare the restore", "{}\n");
        await sh(': > "$1/ready" && mv "$1" "$2"', [fresh, `${at.data}/restore`], "Can't prepare the restore");
    }

    /** What became of a staged restore. @returns {Promise<"waiting" | "failed" | "done">} */
    async function staged() {
        const r = await Process.Run("/bin/sh", ["-c", '[ -e "$1/restore/ready" ] && echo waiting && exit; [ -e "$1/restore-failed" ] && echo failed && exit; echo done', "sh", at.data]);
        return /** @type {"waiting" | "failed" | "done"} */ (r.stdout.trim());
    }
    const unstage = () => ok("rm", ["-rf", `${at.data}/restore`, `${at.data}/restore.new`, `${at.data}/restore-failed`], "Can't cancel the restore");
    /** The ones of `paths` that are still there. @param {string[]} paths @returns {Promise<string[]>} */
    async function there(paths) {
        const r = await Process.Run("/bin/sh", ["-c", 'for f in "$@"; do if [ -f "$f" ]; then echo 1; else echo 0; fi; done', "sh", ...paths]);
        const marks = r.stdout.split("\n");
        return paths.filter((_, i) => marks[i] === "1");
    }
    /** @param {string[]} paths */
    const remove = (paths) => (paths.length ? Process.Run("rm", ["-f", "--", ...paths]) : undefined);
    /** @param {string} path */
    async function expand(path) {
        const p = path.trim();
        return p === "~" || p.startsWith("~/") ? (await ok("/bin/sh", ["-c", 'printf %s "$HOME"'], "No home folder")) + p.slice(1) : p;
    }

    return { pack, unpack, stage, staged, unstage, there, remove, expand };
}

module.exports = { work };
