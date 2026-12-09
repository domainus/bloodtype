#!/usr/bin/env python3
"""Draws Rycast's app icon and writes icon-1024.png and ../icon.icns beside it.

    python3 apps/desktop/assets/icon/build.py     (needs Pillow)

The .icns is packed by hand (an `icns` header, then one PNG per size under its OSType), so it
builds on any OS without Apple's iconutil. The art follows macOS's icon grid: an 824 px rounded
square centred on a 1024 px canvas, with a soft shadow below it.
"""

import io
import struct
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
SS = 4  # supersampling factor for smooth edges
SIZE = 1024
TILE = 824
RADIUS = 185
TOP = (124, 92, 255)  # violet
BOTTOM = (38, 26, 92)  # deep indigo


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def draw() -> Image.Image:
    n = SIZE * SS
    tile = TILE * SS
    off = (n - tile) // 2
    canvas = Image.new("RGBA", (n, n), (0, 0, 0, 0))

    # Shadow under the tile.
    shadow = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle(
        (off, off + 14 * SS, off + tile, off + tile + 14 * SS), RADIUS * SS, fill=(0, 0, 0, 110)
    )
    canvas.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(18 * SS)))

    # Gradient tile.
    grad = Image.new("RGBA", (tile, tile))
    gd = ImageDraw.Draw(grad)
    for y in range(tile):
        gd.line((0, y, tile, y), fill=lerp(TOP, BOTTOM, y / (tile - 1)) + (255,))
    mask = Image.new("L", (tile, tile), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, tile - 1, tile - 1), RADIUS * SS, fill=255)
    canvas.paste(grad, (off, off), mask)

    # The mark: a search bar with a chevron prompt and a caret, a launcher at a glance.
    d = ImageDraw.Draw(canvas)
    s = SS
    bar = (off + 150 * s, off + 300 * s, off + tile - 150 * s, off + 524 * s)
    d.rounded_rectangle(bar, 112 * s, fill=(255, 255, 255, 240))
    cx, cy = bar[0] + 118 * s, (bar[1] + bar[3]) // 2
    w = 34 * s
    d.line((cx - 34 * s, cy - 58 * s, cx + 34 * s, cy, cx - 34 * s, cy + 58 * s), fill=BOTTOM + (255,), width=w, joint="curve")
    for x, y in ((cx - 34 * s, cy - 58 * s), (cx - 34 * s, cy + 58 * s), (cx + 34 * s, cy)):
        d.ellipse((x - w // 2, y - w // 2, x + w // 2, y + w // 2), fill=BOTTOM + (255,))
    caret_x = cx + 110 * s
    d.rounded_rectangle((caret_x, cy - 62 * s, caret_x + 26 * s, cy + 62 * s), 13 * s, fill=TOP + (255,))
    # Two result rows under the bar, fading out (on their own layer: ImageDraw replaces alpha).
    rows = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    rd = ImageDraw.Draw(rows)
    for i, width in enumerate((440, 320)):
        y = bar[3] + (78 + i * 70) * s
        rd.rounded_rectangle((bar[0] + 30 * s, y, bar[0] + (30 + width) * s, y + 34 * s), 17 * s, fill=(255, 255, 255, 150 - i * 60))
    canvas.alpha_composite(rows)
    return canvas.resize((SIZE, SIZE), Image.LANCZOS)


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
    img = draw()
    img.save(HERE / "icon-1024.png", optimize=True)
    (HERE.parent / "icon.icns").write_bytes(icns(img))
    print(f"wrote {HERE / 'icon-1024.png'} and {HERE.parent / 'icon.icns'}")


if __name__ == "__main__":
    main()
