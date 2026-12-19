#!/usr/bin/env python3
"""Scan a saved Horizon world for the renderblock ghost's saved payload.

The ghost block entity keeps three keys in its chunk NBT: `GhostBlock` (the
original block id), `GhostState` (the original state's canonical text, which an
orphan regrows from) and `GhostStage`. Region chunks are compressed (zlib
unless the world says otherwise), so every referenced chunk is decompressed
before it is searched: a world saved with the ghost standing carries
`GhostState`, and one saved after the release restored the original block
does not.

Usage: ghost-saved.py WORLD_DIR
Prints one line:
  chunks=N ghost_state=N oak_log_axis_x=N files=N [skipped=M]
Exit 0 when at least one chunk carries the ghost payload, 3 when none does,
2 on an unreadable world.
"""

from __future__ import annotations

import gzip
import struct
import sys
import zlib
from pathlib import Path

GHOST_KEY = b"GhostState"
OAK_X = b"minecraft:oak_log[axis=x]"


def chunk_payloads(path: Path):
    """Yield every referenced chunk payload of one region file, decompressed."""
    data = path.read_bytes()
    if len(data) < 8192:
        return
    for index in range(1024):
        location = struct.unpack_from(">I", data, index * 4)[0]
        offset, sectors = location >> 8, location & 0xFF
        if offset == 0 or sectors == 0:
            continue
        start = offset * 4096
        if start + 5 > len(data):
            continue
        length = struct.unpack_from(">I", data, start)[0]
        if length < 1:
            continue
        kind = data[start + 4]
        payload = data[start + 5 : start + 4 + length]
        try:
            if kind == 1:
                yield gzip.decompress(payload)
            elif kind == 2:
                yield zlib.decompress(payload)
            elif kind == 3:
                yield payload
            else:
                yield None  # lz4 (or unknown): counted as skipped, never guessed
        except (OSError, zlib.error):
            yield None


def main() -> int:
    if len(sys.argv) != 2:
        sys.stderr.write("usage: ghost-saved.py WORLD_DIR\n")
        return 2
    world = Path(sys.argv[1])
    if not world.is_dir():
        sys.stderr.write(f"ghost-saved: not a world directory: {world}\n")
        return 2
    files = sorted(world.rglob("*.mca"))
    chunks = ghost = oak = skipped = 0
    for path in files:
        for payload in chunk_payloads(path):
            chunks += 1
            if payload is None:
                skipped += 1
                continue
            if GHOST_KEY in payload:
                ghost += 1
            if OAK_X in payload:
                oak += 1
    tail = f" skipped={skipped}" if skipped else ""
    print(
        f"chunks={chunks} ghost_state={ghost} oak_log_axis_x={oak} "
        f"files={len(files)}{tail}"
    )
    return 0 if ghost else 3


if __name__ == "__main__":
    raise SystemExit(main())
