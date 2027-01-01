"""Makes every Northstar app icon file from the one master picture, northstar-icon.svg (repo root), so they all match.

    python scripts\\make-icon.py          (needs: pip install cairosvg pillow)

Writes (paths from the repo root):
    northstar-icon.ico              16, 24, 32, 48, 64, 128, 256 px: the Start menu and desktop shortcuts
    desktop/web/favicon.ico         16, 24, 32, 48 px: the browser tab
    desktop/web/icon.svg            the tab icon in browsers that take SVG (a copy of the master)
    desktop/web/icon-192.png, icon-512.png, apple-touch-icon.png (180): the app manifest and phone home screens,
                                    drawn as a full square because phones and installed apps round the corners themselves
    desktop/web/startup-WxH.png     what an iPhone or iPad shows from the home screen icon until the page is there: the star
                                    far ahead that the page opens with (index.html #splash), still and white. Add a new screen size to SCREENS and to index.html.
At 16 and 24 px the background stars are left out and the star is a quarter larger, so it stays crisp. Run it again after changing the master.
"""

from __future__ import annotations

import io
import re
import shutil
from pathlib import Path

import cairosvg
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
MASTER = ROOT / "northstar-icon.svg"
WEB = ROOT / "desktop" / "web"

STAR = "M12 1.5l2.1 7.4 7.4 2.1-7.4 2.1-2.1 7.4-2.1-7.4L2.5 11l7.4-2.1z"   # as #splash in index.html
STAR_PX = 7
SCREENS = {3: ((375, 812), (390, 844), (393, 852), (402, 874), (414, 736), (414, 896), (420, 912), (428, 926), (430, 932), (440, 956)),   # iPhones: upright only
           2: ((375, 667), (414, 896), (744, 1133), (768, 1024), (810, 1080), (820, 1180), (834, 1112), (834, 1194), (834, 1210), (1024, 1366), (1032, 1376))}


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


def startup(w: int, h: int, px: int) -> None:
    """The star far ahead on the page's background, where and as large as index.html draws it (7 px in the middle, with its glow)."""
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#fff" d="{STAR}"/></svg>'
    star = Image.open(io.BytesIO(cairosvg.svg2png(bytestring=svg.encode(), output_width=STAR_PX * px, output_height=STAR_PX * px))).getchannel("A")
    mask = Image.new("L", (w * px, h * px))
    mask.paste(star, (round((w - STAR_PX) * px / 2), round((h / 2 - STAR_PX * 11 / 24) * px)))   # its middle is at 12,11 of its 24 by 24 box
    glow = mask.filter(ImageFilter.GaussianBlur(4 * px)).point(lambda v: v * 3 // 4)
    flat = lambda c: Image.new("RGB", mask.size, c)
    img = Image.composite(flat("#ffffff"), Image.composite(flat("#ffffff"), flat("#07070a"), glow), mask)
    img.quantize(64, dither=Image.Dither.NONE).save(WEB / f"startup-{w * px}x{h * px}.png", optimize=True)


def main() -> None:
    src = MASTER.read_text(encoding="utf-8")
    tile = {s: render(variant(src, s <= 24, False), s) for s in (16, 24, 32, 48, 64, 128, 256)}
    ico = [tile[s] for s in (16, 24, 32, 48, 64, 128, 256)]
    ico[-1].save(ROOT / "northstar-icon.ico", format="ICO", sizes=[i.size for i in ico], append_images=ico[:-1])
    fav = [tile[s] for s in (16, 24, 32, 48)]
    fav[-1].save(WEB / "favicon.ico", format="ICO", sizes=[i.size for i in fav], append_images=fav[:-1])
    square = variant(src, False, True)
    for s, name in ((180, "apple-touch-icon.png"), (192, "icon-192.png"), (512, "icon-512.png")):
        render(square, s).convert("RGB").save(WEB / name)
    for px, sizes in SCREENS.items():
        for w, h in sizes:
            startup(w, h, px)
            if w > 500:   # an iPad also opens on its side
                startup(h, w, px)
    shutil.copyfile(MASTER, WEB / "icon.svg")
    print("icons written from", MASTER.name)


if __name__ == "__main__":
    main()
