#!/usr/bin/env python3
"""Writes the .DS_Store that says how the disk image opens: a small window, two large icons side by side."""
import plistlib, struct, sys

blob = lambda b: b"blob" + struct.pack(">I", len(b)) + b
plist = lambda **k: blob(plistlib.dumps(k, fmt=plistlib.FMT_BINARY))
spot = lambda x, y: blob(struct.pack(">IIII", x, y, 0xFFFFFFFF, 0xFFFF0000))
records = [  # in Finder's order: by name, then by code
    (".", b"bwsp", plist(WindowBounds="{{240, 160}, {560, 348}}", ShowSidebar=False, ContainerShowSidebar=False, ShowToolbar=False, ShowStatusBar=False, ShowPathbar=False, ShowTabView=False)),
    (".", b"icvl", b"typeicnv"),
    (".", b"icvp", plist(viewOptionsVersion=1, backgroundType=0, backgroundColorRed=1.0, backgroundColorGreen=1.0, backgroundColorBlue=1.0, arrangeBy="none", gridOffsetX=0.0, gridOffsetY=0.0, gridSpacing=100.0,
                         iconSize=128.0, textSize=13.0, labelOnBottom=True, showIconPreview=True, showItemInfo=False)),
    (".", b"vSrn", b"long" + struct.pack(">I", 1)),
    ("Applications", b"Iloc", spot(400, 136)),
    ("WizLab Rust.app", b"Iloc", spot(160, 136)),
]
# one leaf in a buddy-allocated file: the header block at 2048, the tree's at 32, the leaf at 4096
leaf = struct.pack(">II", 0, len(records)) + b"".join(struct.pack(">I", len(n)) + n.encode("utf-16-be") + code + v for n, code, v in records)
assert len(leaf) <= 4096
head = struct.pack(">258I", 3, 0, 2048 | 11, 32 | 5, 4096 | 12, *[0] * 253)
head += struct.pack(">IB4sI", 1, 4, b"DSDB", 1)
for w in range(32):  # what is free, by power of two
    head += struct.pack(">II", 1, 1 << w) if 6 <= w <= 10 or 13 <= w <= 30 else struct.pack(">I", 0)
out = bytearray(8192)
out[0:32] = struct.pack(">4sIII16x", b"Bud1", 2048, 2048, 2048)
out[32:52] = struct.pack(">5I", 2, 0, len(records), 1, 4096)
out[2048:2048 + len(head)] = head
out[4096:4096 + len(leaf)] = leaf
with open(sys.argv[1], "wb") as o:
    o.write(struct.pack(">I", 1) + out)
