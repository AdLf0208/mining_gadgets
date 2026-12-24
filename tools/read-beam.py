#!/usr/bin/env python3
"""Count laser-beam pixels in a horizon-ctl screenshot.

The beam is drawn as unlit world lines from the camera to the aimed
face: an outer ribbon in the gadget's own outer colour (0xFFFF0000,
the upstream default, around a white core). This reader counts
near-pure pixels of one channel inside the frame's beam band (x 56%-82%,
y 18%-92%): by default near-pure-red (R>200, G<40, B<40; the rendered beam
samples at (251,0,0)/(250,0,0) over the dark End, while hearts/chat reds sit
at (212,42,42)/(255,85,85)); `green` counts G>200, R<40, B<40 instead, for a
gadget whose outer colour was turned green. The band holds the beam's
lower-right diagonal while staying clear of the chat overlay at the left
(its red system line ends near x671px = 52% and counted 495 false positives
in both frames at a 48% left edge, run 49595407281 read-opened frames: the
control frame shows no beam) and of the hearts row at the bottom-left. The
near-camera part of the quad lands low, below y72%, so the band runs to
y92%. The thresholds are tight on purpose: a loose red-dominant cut counts
warm stone texels in both the aimed and the control frame (measured 385 in
each, run 49586619889), while the unlit beam line itself lands at full
strength.

Usage: read-beam.py SHOT.png [red|green]
Prints one line: beam_pixels=N frame=WxH
Exit 2 on a bad file or unreadable frame.
"""

from __future__ import annotations

import sys

try:
    from PIL import Image
except ImportError:  # pragma: no cover
    sys.stderr.write("read-beam: Pillow is required (python3 -m pip install pillow)\n")
    raise SystemExit(2)


def main() -> int:
    if len(sys.argv) not in (2, 3):
        sys.stderr.write("usage: read-beam.py SHOT.png [red|green]\n")
        return 2
    channel = sys.argv[2] if len(sys.argv) == 3 else "red"
    if channel not in ("red", "green"):
        sys.stderr.write(f"read-beam: unknown channel {channel!r} (red|green)\n")
        return 2
    try:
        img = Image.open(sys.argv[1]).convert("RGB")
    except Exception as exc:  # noqa: BLE001 - any unreadable frame is exit 2
        sys.stderr.write(f"read-beam: cannot read {sys.argv[1]}: {exc}\n")
        return 2
    width, height = img.size
    x0, x1 = int(width * 0.56), int(width * 0.82)
    y0, y1 = int(height * 0.18), int(height * 0.92)
    crop = img.crop((x0, y0, x1, y1))
    if channel == "green":
        count = sum(
            1
            for r, g, b in crop.getdata()
            if g > 200 and r < 40 and b < 40
        )
    else:
        count = sum(
            1
            for r, g, b in crop.getdata()
            if r > 200 and g < 40 and b < 40
        )
    print(f"beam_pixels={count} frame={width}x{height}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
