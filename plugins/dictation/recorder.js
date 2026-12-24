// The programs Dictation runs. Each script is fixed text: paths and settings reach it as arguments
// (`$1`, `$2`…), never as part of the script.
//
// A plugin's programs run once and are waited for, so the recorder is started in the background and
// known by its pid file. It is only ever stopped by that pid, and only while the process there still
// has our recording's path on its command line: a pid left from before a restart may be anyone's.

const SHELL = "/bin/sh";
/** `$1` is the folder; sets `pid` when our recorder runs. */
const OURS = 'pid=$(cat "$1/pid" 2>/dev/null); case "$(ps -ww -p "${pid:-0}" -o args= 2>/dev/null)" in *"$1/recording.wav"*) ;; *) pid= ;; esac\n';

// `set -m` gives the recorder its own process group and keeps interrupts on for it (a shell
// otherwise starts background programs deaf to SIGINT, which is how it is asked to finish its file).
// Debian's shell can't do that without a terminal; GNU's `env` can.
const START = `${OURS}[ -z "$pid" ] || { echo "already recording" >&2; exit 1; }
umask 077; mkdir -p "$1" || exit 1
rm -f "$1/recording.wav" "$1/pid"
dir=$1; shift
set -m 2>/dev/null
hears=; env --default-signal=INT true 2>/dev/null && hears="env --default-signal=INT"
$hears "$@" </dev/null >/dev/null 2>"$dir/log" &
pid=$!
echo "$pid" >"$dir/pid"
sleep 0.5
kill -0 "$pid" 2>/dev/null || { tail -n 3 "$dir/log" >&2; rm -f "$dir/pid"; exit 1; }`;

// `$2` is where the finished recording goes.
const STOP = `${OURS}if [ -n "$pid" ]; then
  kill -INT "$pid"
  n=0; while kill -0 "$pid" 2>/dev/null && [ $n -lt 50 ]; do sleep 0.1; n=$((n+1)); done
  kill -KILL "$pid" 2>/dev/null
fi
rm -f "$1/pid" "$1/log"
mv "$1/recording.wav" "$2"`;

/** Whether it records now. */
const STATUS = `${OURS}[ -n "$pid" ]`;
/** Audio nobody will come back for. */
const SWEEP = `${OURS}[ -n "$pid" ] || rm -rf "$1"`;
const REMOVE = 'rm -rf -- "$@"';
const FIND = 'for t in "$@"; do command -v "$t" >/dev/null 2>&1 && echo "$t"; done; exit 0';
/** The file `$1` as an absolute path, when it is there. */
const LOCATE = 'f=$1; case "$f" in "~/"*) f=$HOME/${f#"~/"} ;; esac; [ -f "$f" ] && printf %s "$f"';
const LIST = 'ls "$1" 2>/dev/null; exit 0';

// url, folder, file name, size, SHA-256. Goes on where an earlier download stopped.
const DOWNLOAD = `mkdir -p "$2" || exit 1
part=$2/$3.part
have=$(wc -c <"$part" 2>/dev/null || echo 0)
if [ "$have" -lt "$4" ]; then
  curl -q -fsSL --proto =https --proto-redir =https --max-time 570 -C - -o "$part" "$1" || exit 1
fi
sum=$({ shasum -a 256 "$part" || sha256sum "$part"; } 2>/dev/null | cut -c1-64)
[ "$sum" = "$5" ] || { rm -f "$part"; echo "The download doesn't match its checksum, so it was deleted." >&2; exit 2; }
mv "$part" "$2/$3"`;

const RECORDERS = { macos: ["ffmpeg", "rec"], linux: ["pw-record", "parecord"] };
const TRANSCRIBERS = ["whisper-cli", "mlx_whisper", "whisper"];

/**
 * The recorder's command line: 16 kHz mono, what Whisper hears, and an end after `seconds`.
 * @param {string} tool @param {string} file @param {number} seconds
 */
function record(tool, file, seconds) {
    // Linux's recorders have no limit of their own.
    const limited = ["timeout", "-s", "INT", "-k", "5", String(seconds)];
    switch (tool) {
        case "ffmpeg": return ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "avfoundation", "-i", ":default", "-t", String(seconds), "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", file];
        case "rec": return ["rec", "-q", "-c", "1", "-r", "16000", "-b", "16", file, "trim", "0", String(seconds)];
        case "pw-record": return [...limited, "pw-record", "--rate", "16000", "--channels", "1", "--format", "s16", file];
        default: return [...limited, "parecord", "--rate=16000", "--channels=1", "--format=s16le", "--file-format=wav", file];
    }
}

const LANGUAGES = {
    "Detect Language": "auto", Arabic: "ar", Chinese: "zh", Czech: "cs", Danish: "da", Dutch: "nl", English: "en", Finnish: "fi", French: "fr", German: "de",
    Greek: "el", Hebrew: "he", Hindi: "hi", Hungarian: "hu", Indonesian: "id", Italian: "it", Japanese: "ja", Korean: "ko", Norwegian: "no", Polish: "pl",
    Portuguese: "pt", Romanian: "ro", Russian: "ru", Spanish: "es", Swedish: "sv", Thai: "th", Turkish: "tr", Ukrainian: "uk", Vietnamese: "vi",
};

/** Runs `$3…`, then prints the text file it left in the folder `$1` under the name `$2`. */
const TO_FILE = 'dir=$1; name=$2; shift 2; "$@" >/dev/null || exit 1; cat "$dir/$name.txt"';

/**
 * How to turn `file` into text on standard output. The Python ones write a file, in `dir`.
 * @param {string} tool @param {string} file @param {string} dir @param {string} language @param {string} model whisper-cli's model file
 * @param {string} [hint] words it should know
 * @returns {{ program: string, args: string[] }}
 */
function transcribe(tool, file, dir, language, model, hint) {
    if (tool === "whisper-cli") return { program: tool, args: ["-m", model, "-f", file, "-l", language, "-nt", "-np", ...(hint ? ["--prompt", hint] : [])] };
    const name = file.split("/").pop().replace(/\.wav$/, "");
    const spoken = language === "auto" ? [] : ["--language", language];
    const args = tool === "whisper"
        ? ["whisper", file, "--model", "base", "--fp16", "False", "--output_format", "txt", "--output_dir", dir, ...spoken, ...(hint ? ["--initial_prompt", hint] : [])]
        : ["mlx_whisper", file, "--model", "mlx-community/whisper-base-mlx", "--output-format", "txt", "--output-dir", dir, ...spoken, ...(hint ? ["--initial-prompt", hint] : [])];
    return { program: SHELL, args: ["-c", TO_FILE, "sh", dir, name, ...args] };
}

/** What was said: Whisper's marks for silence and noises go, and its line breaks are no paragraphs. @param {string} out */
function spoken(out) {
    return out.replace(/\[[^\]\n]*\]|\((?:silence|music|noise|inaudible)[^)\n]*\)/gi, " ").replace(/\s+/g, " ").trim();
}

/** whisper.cpp's own models (huggingface.co/ggerganov/whisper.cpp, MIT) at one revision, with its checksums. */
const REVISION = "5359861c739e955e79d9a303bcbc70fb988958b1";
const MODELS = [
    { file: "ggml-base.bin", title: "Base", note: "Fast, good for clear speech", size: 147951465, sha: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe" },
    { file: "ggml-small-q5_1.bin", title: "Small", note: "More accurate, slower", size: 190085487, sha: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb" },
    { file: "ggml-large-v3-turbo-q5_0.bin", title: "Large Turbo", note: "Most accurate, wants a fast computer", size: 574041195, sha: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2" },
];
/** @param {string} file */
const modelUrl = (file) => `https://huggingface.co/ggerganov/whisper.cpp/resolve/${REVISION}/${file}`;

module.exports = { SHELL, START, STOP, STATUS, SWEEP, REMOVE, FIND, LOCATE, LIST, DOWNLOAD, RECORDERS, TRANSCRIBERS, LANGUAGES, MODELS, modelUrl, record, transcribe, spoken };
