#!/usr/bin/env -S uv run --with numpy --with safetensors
"""Packs a static embedding model as `resources/meaning/model.bin`, which `libs/recall/model.blood`
maps and looks words up in without reading it first.

  scripts/gen-meaning-model.py FOLDER    a clone of huggingface.co/minishlab/blink-8M-int8 (MIT)

Little-endian: "BTM1", words, numbers per word, slots (a power of two), bytes of text; `slots` u16, a
word's number and one (0 is free), found by FNV-1a and the next free slot; words + 1 u32 offsets; the
text, padded to 16; and each word's numbers, i8."""
import json, pathlib, struct, sys
import numpy as np
from safetensors.numpy import load_file

folder = pathlib.Path(sys.argv[1])
vocab = json.loads((folder / "tokenizer.json").read_text())["model"]["vocab"]
numbers = load_file(folder / "model.safetensors")["embeddings"]
words = [w.encode() for w, _ in sorted(vocab.items(), key=lambda x: x[1])]
assert numbers.dtype == np.int8 and numbers.shape[0] == len(words) < 65535

SLOTS = 1 << 16
slots = [0] * SLOTS
for i, w in enumerate(words):
    h = 0x811C9DC5
    for b in w:
        h = ((h ^ b) * 0x01000193) & 0xFFFFFFFF
    h = (h ^ (h >> 16)) & (SLOTS - 1)
    while slots[h]:
        h = (h + 1) & (SLOTS - 1)
    slots[h] = i + 1

text = b"".join(words)
offsets = [0]
for w in words:
    offsets.append(offsets[-1] + len(w))
out = b"BTM1" + struct.pack("<4I", len(words), numbers.shape[1], SLOTS, len(text))
out += struct.pack(f"<{SLOTS}H", *slots) + struct.pack(f"<{len(offsets)}I", *offsets) + text
out += b"\0" * (-len(out) % 16) + numbers.tobytes()
path = pathlib.Path(__file__).parent.parent / "resources/meaning/model.bin"
path.parent.mkdir(exist_ok=True)
path.write_bytes(out)
print(path, len(out))
