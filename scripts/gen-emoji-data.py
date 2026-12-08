#!/usr/bin/env python3
"""Generates plugins/emoji/data.js from Unicode's emoji list and CLDR's English annotations.

Inputs (download them yourself; Unicode data is under the Unicode License, see
plugins/emoji/UNICODE-LICENSE.txt):
  emoji-test.txt   https://github.com/unicode-org/cldr/blob/main/tools/cldr-code/src/main/resources/org/unicode/cldr/util/data/emoji/emoji-test.txt
  en.xml           https://github.com/unicode-org/cldr/blob/main/common/annotations/en.xml
  en_derived.xml   https://github.com/unicode-org/cldr/blob/main/common/annotationsDerived/en.xml

  python3 -I scripts/gen-emoji-data.py emoji-test.txt en.xml en_derived.xml > plugins/emoji/data.js

The output is one string per table, one entry per line, so the plugin's VM parses a few
string literals instead of thousands of object literals (Psychoscript loads it in a few ms).
"""

import re
import sys
import unicodedata
import xml.etree.ElementTree as ET

# Emoji newer than this aren't drawn by the fonts most people have yet (macOS 14, Noto 2023).
MAX_VERSION = 15.1
# Keyboard symbols CLDR doesn't annotate (or names after their shape): Mac menu glyphs.
KEYBOARD = {
    "⌘": ("command", "cmd key mac"),
    "⌥": ("option", "alt opt key mac"),
    "⇧": ("shift", "key arrow"),
    "⌃": ("control", "ctrl key"),
    "⎋": ("escape", "esc key"),
    "↩": ("return", "enter key"),
    "⌫": ("delete", "backspace key"),
    "⌦": ("forward delete", "del key"),
    "⇥": ("tab", "key"),
    "⇪": ("caps lock", "key"),
    "⏏": ("eject", "key"),
    "␣": ("space", "key blank"),
}
TONES = ["\U0001F3FB", "\U0001F3FC", "\U0001F3FD", "\U0001F3FE", "\U0001F3FF"]


def annotations(paths):
    keywords, names = {}, {}
    for path in paths:
        for a in ET.parse(path).getroot().iter("annotation"):
            cp = a.get("cp")
            text = (a.text or "").strip()
            if a.get("type") == "tts":
                names.setdefault(cp, text)
            else:
                keywords.setdefault(cp, [k.strip() for k in text.split("|") if k.strip()])
    return keywords, names


def clean(s):
    return s.replace("\t", " ").replace("\n", " ").replace("\\", "\\\\").replace("`", "\\`").replace("${", "\\${")


def main(test_path, *ann_paths):
    keywords, names = annotations(ann_paths)
    group = ""
    emoji = []  # (glyph, name, keywords, group, tones)
    seen = set()
    by_glyph = {}
    line_re = re.compile(r"^([0-9A-F ]+?)\s*;\s*fully-qualified\s*#\s*(\S+)\s+E(\d+\.\d+)\s+(.*)$")
    for line in open(test_path, encoding="utf-8"):
        if line.startswith("# group:"):
            group = line.split(":", 1)[1].strip()
            continue
        m = line_re.match(line.strip())
        if not m or group == "Component":
            continue
        glyph, version, name = m.group(2), float(m.group(3)), m.group(4)
        if version > MAX_VERSION:
            continue
        if any(t in glyph for t in TONES):
            # A toned variant: mark its base as toneable when the variant is base + modifier.
            base = glyph
            for t in TONES:
                base = base.replace(t, "")
            if base in by_glyph or base.replace("️", "") in by_glyph:
                key = base if base in by_glyph else base.replace("️", "")
                if len(glyph.replace("️", "")) == len(key.replace("️", "")) + 1 and glyph.replace("️", "")[1] in TONES:
                    by_glyph[key][4] = 1
            continue
        if glyph in seen:
            continue
        seen.add(glyph)
        bare = glyph.replace("️", "")
        kws = keywords.get(bare) or keywords.get(glyph) or []
        title = names.get(bare) or names.get(glyph) or name
        kws = [k for k in kws if k.lower() != title.lower()]
        entry = [glyph, title, kws, group, 0]
        emoji.append(entry)
        by_glyph[glyph] = entry

    groups = []
    for e in emoji:
        if e[3] not in groups:
            groups.append(e[3])

    # Symbols: single code points CLDR names that aren't emoji, letters or digits.
    emoji_set = {e[0].replace("️", "") for e in emoji}
    symbols = []
    for cp, kws in keywords.items():
        if len(cp) != 1 or cp in emoji_set or ord(cp) < 0xA0:
            continue
        cat = unicodedata.category(cp)
        if not (cat.startswith("S") or cat in ("Po", "Pd", "Pi", "Pf", "No")):
            continue
        title = names.get(cp) or unicodedata.name(cp, "").lower()
        if not title:
            continue
        kind = {"Sm": "Math", "Sc": "Currency", "Sk": "Modifier"}.get(cat, "Symbol")
        if 0x2190 <= ord(cp) <= 0x21FF or 0x27F0 <= ord(cp) <= 0x27FF or 0x2B00 <= ord(cp) <= 0x2BFF:
            kind = "Arrows"
        symbols.append((cp, title, [k for k in kws if k.lower() != title.lower()], kind))
    symbols = [s for s in symbols if s[0] not in KEYBOARD]
    symbols += [(cp, t, k.split(), "Keyboard") for cp, (t, k) in KEYBOARD.items() if cp not in emoji_set]
    symbols.sort(key=lambda s: (s[3] != "Keyboard", ord(s[0])))

    out = sys.stdout
    out.write("// Generated by scripts/gen-emoji-data.py from Unicode's emoji-test.txt (Emoji 18.0, entries up to\n")
    out.write(f"// E{MAX_VERSION}) and CLDR's English annotations. Do not edit. Unicode License: UNICODE-LICENSE.txt.\n")
    out.write("// One entry per line: glyph, name, keywords (space separated), group index, toneable (1/0).\n\n")
    out.write("const GROUPS = " + repr(groups).replace("'", '"') + ";\n\n")
    out.write("const EMOJI = `\n")
    for g, title, kws, grp, tone in emoji:
        out.write(f"{clean(g)}\t{clean(title)}\t{clean(' '.join(kws))}\t{groups.index(grp)}\t{tone}\n")
    out.write("`;\n\n")
    out.write("// glyph, name, keywords, kind.\nconst SYMBOLS = `\n")
    for cp, title, kws, kind in symbols:
        out.write(f"{clean(cp)}\t{clean(title)}\t{clean(' '.join(kws))}\t{kind}\n")
    out.write("`;\n\nmodule.exports = { GROUPS, EMOJI, SYMBOLS };\n")
    print(f"{len(emoji)} emoji, {len(symbols)} symbols", file=sys.stderr)


if __name__ == "__main__":
    main(*sys.argv[1:])
