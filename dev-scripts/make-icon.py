#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Draws iPain's icon: a phone with a broken screen and a sticking plaster.

Small sizes have their own, simpler drawings on whole pixels, because a
shrunken large one would be a blur. Needs rsvg-convert and Pillow. Writes
res/icon.png and res/icon.ico.
"""

import io
import subprocess
import sys
from pathlib import Path

from PIL import Image

RES = Path(__file__).resolve().parent.parent / "res"

DEFS = """
<linearGradient id="body" x1="0" y1="0" x2="1" y2="1">
  <stop offset="0" stop-color="#e4e9ef"/><stop offset=".45" stop-color="#98a1ad"/>
  <stop offset="1" stop-color="#5d6570"/></linearGradient>
<linearGradient id="screen" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#5fb4ea"/><stop offset=".55" stop-color="#2670b8"/>
  <stop offset="1" stop-color="#143f80"/></linearGradient>
<linearGradient id="tape" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#f4cd9b"/><stop offset=".45" stop-color="#e8b57c"/>
  <stop offset="1" stop-color="#cf935a"/></linearGradient>
<linearGradient id="pad" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#fbe6c8"/><stop offset="1" stop-color="#ecc797"/></linearGradient>
<filter id="blur" x="-30%" y="-30%" width="160%" height="160%">
  <feGaussianBlur stdDeviation="5"/></filter>
<filter id="blur2" x="-30%" y="-30%" width="160%" height="160%">
  <feGaussianBlur stdDeviation="3.5"/></filter>
<clipPath id="glass"><rect x="-51" y="-88" width="102" height="164" rx="6"/></clipPath>
<clipPath id="phone"><rect x="-64" y="-114" width="128" height="228" rx="23"/></clipPath>
"""


def large():
    # Where the phone hit the ground, and the cracks from there
    cracks = [
        [(24, -62), (6, -50), (-9, -53), (-29, -36), (-52, -37)],
        [(24, -62), (10, -72), (4, -89)],
        [(24, -62), (38, -73), (40, -89)],
        [(24, -62), (40, -54), (52, -57)],
        [(24, -62), (28, -40), (20, -22), (27, 2), (17, 26), (24, 50), (18, 77)],
        [(24, -62), (12, -38), (-6, -20), (-14, 6), (-36, 24), (-52, 27)],
        [(28, -40), (43, -30), (52, -14)],
        [(17, 26), (-3, 41), (-13, 60), (-30, 77)],
        [(24, 50), (40, 58), (52, 74)],
    ]
    shards = [
        ("24,-62 6,-50 -9,-53 -29,-36 -52,-37 -52,-89 4,-89 10,-72", "#fff", 0.17),
        ("24,-62 12,-38 -6,-20 -14,6 -36,24 -52,27 -52,-37 -29,-36 -9,-53 6,-50", "#fff", 0.05),
        ("24,-62 28,-40 43,-30 52,-14 52,-57 40,-54", "#fff", 0.20),
        ("24,-62 38,-73 40,-89 4,-89 10,-72", "#04204a", 0.18),
        ("17,26 -3,41 -13,60 -30,77 18,77 24,50", "#fff", 0.13),
        ("24,50 40,58 52,74 52,77 18,77", "#04204a", 0.25),
    ]
    out = ['<g transform="translate(128 125) rotate(11) scale(.99)">']
    out.append(
        '<rect x="-62" y="-106" width="124" height="226" rx="23" fill="#000" '
        'opacity=".42" filter="url(#blur)"/>'
    )
    out.append('<rect x="-64" y="-114" width="128" height="228" rx="23" fill="#3a4049"/>')
    out.append('<rect x="-62" y="-112" width="124" height="224" rx="21" fill="url(#body)"/>')
    out.append('<rect x="-57.5" y="-107.5" width="115" height="215" rx="17" fill="#17191d"/>')
    out.append('<rect x="-15" y="-100" width="30" height="4.6" rx="2.3" fill="#565c66"/>')
    out.append('<rect x="-18" y="87" width="36" height="11" rx="5.5" fill="#0d0e11"/>')
    out.append('<rect x="-18" y="88.6" width="36" height="11" rx="5.5" fill="#4b515b" opacity=".5"/>')
    out.append('<rect x="-17" y="87.6" width="34" height="10" rx="5" fill="#101216"/>')
    out.append('<g clip-path="url(#glass)"><rect x="-51" y="-88" width="102" height="164" fill="url(#screen)"/>')
    for points, color, opacity in shards:
        out.append(f'<polygon points="{points}" fill="{color}" opacity="{opacity}"/>')
    for crack in cracks:
        points = " ".join(f"{x},{y}" for x, y in crack)
        moved = " ".join(f"{x + 1.3},{y + 1.5}" for x, y in crack)
        out.append(f'<polyline points="{moved}" fill="none" stroke="#062048" stroke-width="2.6" opacity=".55"/>')
        out.append(f'<polyline points="{points}" fill="none" stroke="#eaf6ff" stroke-width="2.1" stroke-linejoin="bevel"/>')
    out.append('<polygon points="24,-70 31,-64 29,-55 20,-55 16,-63" fill="#0a1b38"/>')
    out.append("</g></g>")

    # The plaster goes around the edges, so its shadow is only on the phone.
    tape = 'x="-119" y="-33" width="238" height="66" rx="31"'
    place = "translate(127 146) rotate(-33)"
    out.append(
        '<g transform="translate(128 125) rotate(11) scale(.99)"><g clip-path="url(#phone)">'
        '<g transform="scale(1.0101) rotate(-11) translate(-128 -125)">'
        f'<g transform="translate(2 8) {place}"><rect {tape} fill="#000" opacity=".6" filter="url(#blur2)"/></g>'
        "</g></g></g>"
    )
    out.append(f'<g transform="{place}">')
    out.append(f'<rect {tape} fill="#8f5a2c"/>')
    out.append('<rect x="-117.4" y="-31.4" width="234.8" height="62.8" rx="29.6" fill="url(#tape)"/>')
    out.append('<path d="M-92,-29.6 H92" stroke="#fff3dd" stroke-width="2" opacity=".75" stroke-linecap="round"/>')
    out.append('<rect x="-37" y="-31.4" width="74" height="62.8" fill="#a86c38" opacity=".55"/>')
    out.append('<rect x="-35" y="-31.4" width="70" height="62.8" fill="url(#pad)"/>')
    for side in (-1, 1):
        for column in range(4):
            for row in range(3 if column % 2 else 4):
                x = side * (52 + 14 * column)
                y = (row - (1 if column % 2 else 1.5)) * 14.5
                if column == 3 and abs(y) > 16:
                    continue
                out.append(f'<circle cx="{x}" cy="{y + 1}" r="3.1" fill="#fbdcb0" opacity=".8"/>')
                out.append(f'<circle cx="{x}" cy="{y}" r="2.9" fill="#a56a37"/>')
    out.append("</g>")
    return 256, "".join(out)


def medium():
    # For 32 to 48 pixels; one unit is a pixel at 48.
    out = ['<rect x="10" y="1" width="28" height="46" rx="5.5" fill="#4a515c"/>']
    out.append('<rect x="11" y="2" width="26" height="44" rx="4.5" fill="#aab2bd"/>')
    out.append('<rect x="12" y="3" width="24" height="42" rx="3.5" fill="#1b1d22"/>')
    out.append('<rect x="13" y="7" width="22" height="33" fill="url(#screen)"/>')
    out.append('<polygon points="13,7 25,7 28,13 20,18 13,18" fill="#fff" opacity=".2"/>')
    out.append('<polygon points="28,13 35,10 35,21 29,21" fill="#fff" opacity=".22"/>')
    out.append(
        '<path d="M25,7 28,13 20,18 13,18 M28,13 35,10 M28,13 29,21 27,40 M29,21 35,22" fill="none" '
        'stroke="#eaf6ff" stroke-width="1.3" stroke-linejoin="bevel"/>'
    )
    out.append('<rect x="20" y="42" width="8" height="1.6" rx=".8" fill="#5a606b"/>')
    out.append('<g transform="translate(24 28) rotate(-33)">')
    out.append('<rect x="-23" y="-7.2" width="46" height="14.4" rx="6.6" fill="#7d4c23"/>')
    out.append('<rect x="-22" y="-6.2" width="44" height="12.4" rx="5.6" fill="url(#tape)"/>')
    out.append('<rect x="-7" y="-6.2" width="14" height="12.4" fill="#fbe6c8"/>')
    for x in (-16.5, -11.5, 11.5, 16.5):
        for y in (-2.4, 2.4):
            out.append(f'<circle cx="{x}" cy="{y}" r="1.15" fill="#a0632f"/>')
    out.append("</g>")
    return 48, "".join(out)


def small():
    # For 16 to 24 pixels; one unit is a pixel at 16.
    out = ['<rect x="3" y="0" width="10" height="16" rx="2" fill="#7d8591"/>']
    out.append('<rect x="3.7" y=".7" width="8.6" height="14.6" rx="1.4" fill="#15171b"/>')
    out.append('<rect x="4" y="2" width="8" height="11" fill="#3d92d6"/>')
    out.append('<path d="M9,2 10,4.5 12,5.5 M10,4.5 7,6.5" fill="none" stroke="#fff" stroke-width=".9"/>')
    out.append('<rect x="7" y="14" width="2" height="1" fill="#6a717c"/>')
    out.append('<g transform="translate(8 9.2) rotate(-33)">')
    out.append('<rect x="-8" y="-3" width="16" height="6" rx="2.8" fill="#6d3f1a"/>')
    out.append('<rect x="-7.2" y="-2.2" width="14.4" height="4.4" rx="2" fill="#efbd84"/>')
    out.append('<rect x="-2.2" y="-2.2" width="4.4" height="4.4" fill="#fff0d8"/>')
    out.append("</g>")
    return 16, "".join(out)


def render(size):
    drawing = small if size <= 24 else medium if size <= 48 else large
    units, content = drawing()
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" '
        f'viewBox="0 0 {units} {units}"><defs>{DEFS}</defs>{content}</svg>'
    )
    png = subprocess.run(["rsvg-convert"], input=svg.encode(), stdout=subprocess.PIPE, check=True)
    return Image.open(io.BytesIO(png.stdout)).convert("RGBA")


def draw_for_android():
    """Android cuts icons into a shape, so it needs more space around it."""
    units, content = large()
    size = 432
    inner = 250
    offset = (size - inner) / 2
    scale = inner / units
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}">'
        f"<defs>{DEFS}</defs>"
        f'<g transform="translate({offset} {offset}) scale({scale})">{content}</g></svg>'
    )
    png = subprocess.run(["rsvg-convert"], input=svg.encode(), stdout=subprocess.PIPE, check=True)
    return Image.open(io.BytesIO(png.stdout)).convert("RGBA")


def main():
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else RES
    sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
    images = [render(size) for size in sizes]
    images[-1].save(folder / "icon.png", optimize=True)
    images[-1].save(
        folder / "icon.ico",
        sizes=[(size, size) for size in sizes],
        append_images=images[:-1],
    )
    android = RES.parent / "android/res/drawable-nodpi/icon_foreground.png"
    draw_for_android().save(android, optimize=True)


if __name__ == "__main__":
    main()
