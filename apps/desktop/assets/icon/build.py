#!/usr/bin/env python3
"""Packs Rycast's app icon, icon-1024.png (rendered from icon.svg by render.cjs), into
../icon.icns.

    node apps/desktop/assets/icon/render.cjs     (needs Playwright's Chromium)
    python3 apps/desktop/assets/icon/build.py    (needs Pillow)

The .icns is packed by hand (an `icns` header, then one PNG per size under its OSType), so it
builds on any OS without Apple's iconutil. The art follows macOS's icon grid: an 824 px rounded
square centred on a 1024 px canvas, with a soft shadow below it.
"""

import io
import struct
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent


# OSType -> pixel size (the @2x types reuse a larger bitmap under their own tag).
ICNS_TYPES = [
    (b"icp4", 16), (b"icp5", 32), (b"icp6", 64), (b"ic07", 128), (b"ic08", 256), (b"ic09", 512),
    (b"ic10", 1024), (b"ic11", 32), (b"ic12", 64), (b"ic13", 256), (b"ic14", 512),
]


def icns(img: Image.Image) -> bytes:
    chunks = b""
    for tag, px in ICNS_TYPES:
        buf = io.BytesIO()
        img.resize((px, px), Image.LANCZOS).save(buf, "PNG", optimize=True)
        data = buf.getvalue()
        chunks += tag + struct.pack(">I", len(data) + 8) + data
    return b"icns" + struct.pack(">I", len(chunks) + 8) + chunks


def main() -> None:
    img = Image.open(HERE / "icon-1024.png").convert("RGBA")
    (HERE.parent / "icon.icns").write_bytes(icns(img))
    print(f"wrote {HERE.parent / 'icon.icns'}")


if __name__ == "__main__":
    main()
