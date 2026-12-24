#!/usr/bin/env python3
"""Count pixels that differ between a ghost frame and its control.

Both frames are taken with the same aim: the ghost frame while the
renderblock stands over the aimed cell, the control frame after the
release restored the original block. The crop is the centre of the frame
(around the crosshair, where the aimed cell sits), and a pixel counts when
its summed RGB delta exceeds THRESHOLD. Two identical frames therefore read
zero, and the crack overlay (plus the block-entity vs terrain lighting
difference) reads positive.

Usage: read-ghost.py GHOST.png CONTROL.png
Prints one line: ghost_diff_pixels=N frame=WxH crop=x0,y0,x1,y1
Exit 2 on a bad file or mismatched frame sizes.
"""

from __future__ import annotations

import sys

try:
    from PIL import Image
except ImportError:  # pragma: no cover
    sys.stderr.write("read-ghost: Pillow is required (python3 -m pip install pillow)\n")
    raise SystemExit(2)

# A pixel differs when its summed channel delta passes this: the crack
# overlay changes a face's texels, while frame-noise from the same scene
# stays under it.
THRESHOLD = 48
# The aimed cell sits at the crosshair: this crop holds it and stays clear
# of the hand (bottom-right), the chat (left) and the hotbar (bottom).
# Measured on run 50156940226 (1280x720): the cell spans about x 545-740,
# y 215-375, and the hand starts at y ~390, so the box stops above both.
CROP_X = (0.40, 0.62)
CROP_Y = (0.26, 0.53)


def main() -> int:
    if len(sys.argv) != 3:
        sys.stderr.write("usage: read-ghost.py GHOST.png CONTROL.png\n")
        return 2
    try:
        ghost = Image.open(sys.argv[1]).convert("RGB")
        control = Image.open(sys.argv[2]).convert("RGB")
    except Exception as exc:  # noqa: BLE001 - any unreadable frame is exit 2
        sys.stderr.write(f"read-ghost: cannot read a frame: {exc}\n")
        return 2
    if ghost.size != control.size:
        sys.stderr.write(
            f"read-ghost: frame sizes differ: {ghost.size} vs {control.size}\n"
        )
        return 2
    width, height = ghost.size
    x0, x1 = int(width * CROP_X[0]), int(width * CROP_X[1])
    y0, y1 = int(height * CROP_Y[0]), int(height * CROP_Y[1])
    ghost_crop = ghost.crop((x0, y0, x1, y1))
    control_crop = control.crop((x0, y0, x1, y1))
    count = 0
    for (r1, g1, b1), (r2, g2, b2) in zip(ghost_crop.getdata(), control_crop.getdata()):
        if abs(r1 - r2) + abs(g1 - g2) + abs(b1 - b2) > THRESHOLD:
            count += 1
    print(
        f"ghost_diff_pixels={count} frame={width}x{height} "
        f"crop={x0},{y0},{x1},{y1}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
