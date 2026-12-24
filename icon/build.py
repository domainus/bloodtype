#!/usr/bin/env python3
"""Packs Blood Type's app icon, icon-1024.png (rendered from icon.svg by render.cjs), into
icon.icns.

    node icon/render.cjs     (needs Playwright's Chromium)
    python3 icon/build.py    (needs Pillow)

The .icns is packed by hand (an `icns` header, then one picture per size under its OSType), so it
builds on any OS without Apple's iconutil. The 16 and 32 px pictures are ARGB, not PNG: in an app's
icon macOS draws a PNG under icp4 or icp5 as static, which System Settings' lists show. The art follows macOS's icon grid: an 824 px rounded
square centred on a 1024 px canvas, with a soft shadow below it.
"""

import io
import struct
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent


# OSType -> pixel size (the @2x types reuse a larger bitmap under their own tag).
ARGB_TYPES = [(b"ic04", 16), (b"ic05", 32)]
PNG_TYPES = [
    (b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024),
    (b"ic11", 32), (b"ic12", 64), (b"ic13", 256), (b"ic14", 512),
]


def pack(channel: bytes) -> bytes:
    """Icns run-length coding: n < 128 is followed by n + 1 bytes as they are, n >= 128 by one byte
    to repeat n - 125 times."""
    out, plain, i = bytearray(), bytearray(), 0

    def flush() -> None:
        for at in range(0, len(plain), 128):
            part = plain[at:at + 128]
            out.append(len(part) - 1)
            out.extend(part)
        plain.clear()

    while i < len(channel):
        run = 1
        while run < 130 and i + run < len(channel) and channel[i + run] == channel[i]:
            run += 1
        if run >= 3:
            flush()
            out += bytes([run + 125, channel[i]])
        else:
            plain += channel[i:i + run]
        i += run
    flush()
    return bytes(out)


def argb(img: Image.Image) -> bytes:
    r, g, b, a = (band.tobytes() for band in img.split())
    # The last byte is spare: macOS ignores the final value of the blue channel without it.
    return b"ARGB" + b"".join(pack(channel) for channel in (a, r, g, b)) + b"\0"


def png(img: Image.Image) -> bytes:
    buf = io.BytesIO()
    img.save(buf, "PNG", optimize=True)
    return buf.getvalue()


def icns(img: Image.Image) -> bytes:
    chunks = b""
    for types, encode in ((ARGB_TYPES, argb), (PNG_TYPES, png)):
        for tag, px in types:
            data = encode(img.resize((px, px), Image.LANCZOS))
            chunks += tag + struct.pack(">I", len(data) + 8) + data
    return b"icns" + struct.pack(">I", len(chunks) + 8) + chunks


def main() -> None:
    img = Image.open(HERE / "icon-1024.png").convert("RGBA")
    (HERE / "icon.icns").write_bytes(icns(img))
    print(f"wrote {HERE / 'icon.icns'}")


if __name__ == "__main__":
    main()
