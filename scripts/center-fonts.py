#!/usr/bin/env python3
"""Centre the capitals of the bundled fonts on their line.

As released, Sofia Sans has 0.9 em above the baseline and 0.3 em below it, and its capitals are
0.655 em tall. Their middle is above the middle of the line, so a label centred in a button sits
too high. This moves the baseline down and leaves the height of the line alone.

Run it after replacing a font in assets/fonts. Running it again changes nothing.
"""

import struct
from pathlib import Path

FONTS = Path(__file__).resolve().parent.parent / "assets" / "fonts"


def checksum(data: bytes) -> int:
    data += b"\0" * (-len(data) % 4)
    return sum(struct.unpack(f">{len(data) // 4}I", data)) & 0xFFFFFFFF


def centre(path: Path) -> None:
    font = bytearray(path.read_bytes())
    records = {}
    for i in range(struct.unpack_from(">H", font, 4)[0]):
        record = 12 + 16 * i
        tag = bytes(font[record : record + 4]).decode()
        records[tag] = (record, *struct.unpack_from(">II", font, record + 8))
    if "MVAR" in records:
        raise SystemExit(f"{path.name}: its metrics vary, which this script does not handle")

    _, hhea, _ = records["hhea"]
    _, os2, _ = records["OS/2"]
    capital = struct.unpack_from(">h", font, os2 + 88)[0]
    ascent, descent = struct.unpack_from(">hh", font, hhea + 4)
    line = ascent - descent
    ascent = (line + capital + 1) // 2
    descent = ascent - line
    struct.pack_into(">hh", font, hhea + 4, ascent, descent)
    struct.pack_into(">hh", font, os2 + 68, ascent, descent)

    head = records["head"][1]
    struct.pack_into(">I", font, head + 8, 0)
    for record, offset, length in records.values():
        struct.pack_into(">I", font, record + 4, checksum(bytes(font[offset : offset + length])))
    whole = (0xB1B0AFBA - checksum(bytes(font))) & 0xFFFFFFFF
    struct.pack_into(">I", font, head + 8, whole)
    path.write_bytes(font)
    print(f"{path.name}: {ascent} above the baseline, {-descent} below")


for path in sorted(FONTS.glob("*.ttf")):
    centre(path)
