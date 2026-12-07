#!/usr/bin/env python3
"""Generate the clean SAVE.BIN template embedded by `crates/save_engine`.

Deterministic and reproducible: run from the repo root with
    python3 -I tools/make_clean_template.py ../Zelauncher/data/game_saves/red/tier_1/bb/SAVE.BIN

Source: Zelollipop's own Zelauncher save (MIT), a real game-produced save at the start of
Broken Bridge on journey 1 with every glyph and mural collected. We keep all game state and
scrub only data identifying other players / Steam accounts. See docs/SAVE_FORMAT.md.
"""

import hashlib
import struct
import sys
from pathlib import Path

SIZE = 0x8000
MAGIC = 0x80000016
SOURCE_SHA256 = "576569894851fe296f547314d57fa608b0ca84ea66377c86742411bb81a06abf"

# (start, length, reason) — byte ranges zeroed in the template.
SCRUB = [
    (0x11C8, 8 * 0x3C, "current-journey companions: name, float, symbol (8 x 0x3C)"),
    (0x158C, 0x15F8 - 0x158C, "companion account-ID list"),
    (0x19A8, 8 * 0x20, "CMATW companions: name[24], account ID, SteamID64 high word (8 x 0x20)"),
]
# (offset, u32 value, reason) — counters made consistent with the scrubbed lists
# and editable fields reset to neutral defaults (the engine always overwrites them).
SET_U32 = [
    (0x1588, 0, "current companion count"),
    (0x198C, 0, "lifetime companions met"),
    (0x08, 0, "robe (patched by engine)"),
    (0x0C, 0, "symbol (patched by engine)"),
    (0x10, 0, "scarf (patched by engine)"),
    (0x14, 0, "scarf mirror (patched by engine)"),
    (0x18, 1, "level (patched by engine)"),
    (0x19A0, 0, "scarf mirror (patched by engine)"),
]

OUT = Path(__file__).resolve().parent.parent / "crates/save_engine/assets/template.bin"


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    src = Path(sys.argv[1]).read_bytes()
    if len(src) != SIZE:
        sys.exit(f"source must be {SIZE} bytes, got {len(src)}")
    if struct.unpack_from("<I", src, 0)[0] != MAGIC:
        sys.exit("source has wrong magic")
    digest = hashlib.sha256(src).hexdigest()
    if SOURCE_SHA256 and digest != SOURCE_SHA256:
        sys.exit(f"source sha256 {digest} != expected {SOURCE_SHA256}")

    buf = bytearray(src)
    for start, length, _ in SCRUB:
        buf[start : start + length] = bytes(length)
    for off, val, _ in SET_U32:
        struct.pack_into("<I", buf, off, val)

    # Sanity: no printable 4+ char ASCII run may remain in companion areas.
    for start, length, why in SCRUB:
        assert not any(buf[start : start + length]), why

    OUT.parent.mkdir(parents=True, exist_ok=True)
    tmp = OUT.with_suffix(".tmp")
    tmp.write_bytes(buf)
    tmp.replace(OUT)
    print(f"source sha256   {digest}")
    print(f"template sha256 {hashlib.sha256(buf).hexdigest()}")
    print(f"wrote {OUT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
