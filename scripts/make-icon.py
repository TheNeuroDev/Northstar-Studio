"""Makes every Northstar app icon file from the one master picture, northstar-icon.svg (repo root), so they all match.

    python scripts\\make-icon.py          (needs: pip install cairosvg pillow)

Writes (paths from the repo root):
    northstar-icon.ico              16, 24, 32, 48, 64, 128, 256 px: the Start menu and desktop shortcuts
    northstar-icon-preview.png      256 px
    desktop/web/favicon.ico         16, 24, 32, 48 px: the browser tab
    desktop/web/icon.svg            the tab icon in browsers that take SVG (a copy of the master)
    desktop/web/icon-192.png, icon-512.png, apple-touch-icon.png (180): the app manifest and phone home screens,
                                    drawn as a full square because phones and installed apps round the corners themselves
At 16 and 24 px the background stars are left out and the star is a quarter larger, so it stays crisp. Run it again after changing the master.
"""

from __future__ import annotations

import io
import re
import shutil
from pathlib import Path

import cairosvg
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
MASTER = ROOT / "northstar-icon.svg"
WEB = ROOT / "desktop" / "web"


def variant(src: str, small: bool, square: bool) -> str:
    if small:   # the background star field: <use xlink:href="#fld" .../>
        src, n = re.subn(r'<use xlink:href="#fld"[^>]*/>', "", src)
        assert n == 1, "the master no longer has its star field group (#fld)"
        # and a slightly larger star, so it reads at a glance
        src, n = re.subn(r'<use xlink:href="#st" x="([\d.]+)" y="([\d.]+)"/>', r'<g transform="translate(\1 \2) scale(1.25)"><use xlink:href="#st"/></g>', src)
        assert n == 1, "the master no longer places its star (#st) with x and y"
    if square:  # the tile's rounded corners (the tile and its clip): a full square instead
        src, n = re.subn(r'rx="22"', 'rx="0"', src)
        assert n == 2, "the master's tile corners (rx=22) changed"
    return src


def render(src: str, size: int) -> Image.Image:
    """Drawn at 4 times the size, then shrunk: smoother edges than drawing small."""
    png = cairosvg.svg2png(bytestring=src.encode("utf-8"), output_width=size * 4, output_height=size * 4)
    return Image.open(io.BytesIO(png)).convert("RGBA").resize((size, size), Image.LANCZOS)


def main() -> None:
    src = MASTER.read_text(encoding="utf-8")
    tile = {s: render(variant(src, s <= 24, False), s) for s in (16, 24, 32, 48, 64, 128, 256)}
    ico = [tile[s] for s in (16, 24, 32, 48, 64, 128, 256)]
    ico[-1].save(ROOT / "northstar-icon.ico", format="ICO", sizes=[i.size for i in ico], append_images=ico[:-1])
    tile[256].save(ROOT / "northstar-icon-preview.png")
    fav = [tile[s] for s in (16, 24, 32, 48)]
    fav[-1].save(WEB / "favicon.ico", format="ICO", sizes=[i.size for i in fav], append_images=fav[:-1])
    square = variant(src, False, True)
    for s, name in ((180, "apple-touch-icon.png"), (192, "icon-192.png"), (512, "icon-512.png")):
        render(square, s).convert("RGB").save(WEB / name)
    shutil.copyfile(MASTER, WEB / "icon.svg")
    print("icons written from", MASTER.name)


if __name__ == "__main__":
    main()
