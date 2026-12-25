#!/usr/bin/env python3
"""Generate ClipX Windows installer graphics (clipx.ico, wizard-sidebar.bmp, wizard-small.bmp)
from assets/icons/app/full.svg and assets/icons/app/clipx.svg."""
from pathlib import Path
import shutil
import subprocess
import tempfile
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "packaging" / "windows"
FULL_SVG = ROOT / "assets" / "icons" / "app" / "full.svg"
ICON_SVG = ROOT / "assets" / "icons" / "app" / "clipx.svg"


def render_svg(svg_path: Path, width: int, height: int, out_png: Path) -> Image.Image:
    if shutil.which("rsvg-convert"):
        subprocess.run(
            ["rsvg-convert", "-w", str(width), "-h", str(height), "-o", str(out_png), str(svg_path)],
            check=True,
        )
    elif shutil.which("magick"):
        subprocess.run(
            ["magick", "-background", "none", str(svg_path), "-resize", f"{width}x{height}", str(out_png)],
            check=True,
        )
    else:
        raise RuntimeError("Neither rsvg-convert nor magick found to render SVG assets")
    return Image.open(out_png).convert("RGBA")


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmpdir:
        tmp = Path(tmpdir)

        # 1. Multi-resolution clipx.ico from assets/icons/app/clipx.svg
        icon_256 = render_svg(ICON_SVG, 256, 256, tmp / "icon256.png")
        icon_256.save(
            OUT / "clipx.ico",
            format="ICO",
            sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
        )

        # 2. Branded dark sidebar (164x314) using assets/icons/app/full.svg
        w, h = 164, 314
        sidebar = Image.new("RGB", (w, h), (18, 20, 26))
        draw = ImageDraw.Draw(sidebar)
        # Subtle vertical gradient matching ClipX dark palette (#12141a -> #181c28)
        for y in range(h):
            t = y / max(1, h - 1)
            r = int(18 + 8 * t)
            g = int(20 + 10 * t)
            b = int(26 + 18 * t)
            draw.line([(0, y), (w, y)], fill=(r, g, b))
        # Subtle right accent border strip
        draw.rectangle([w - 2, 0, w - 1, h], fill=(53, 94, 206))
        # Accent bar at bottom
        draw.rectangle([20, h - 28, w - 20, h - 25], fill=(53, 94, 206))

        logo = render_svg(FULL_SVG, 132, 66, tmp / "full.png")
        sidebar_rgba = sidebar.convert("RGBA")
        sidebar_rgba.alpha_composite(logo, ((w - logo.width) // 2, 42))
        sidebar_rgba.convert("RGB").save(OUT / "wizard-sidebar.bmp", format="BMP")

        # 3. Small wizard header icon (55x58) using assets/icons/app/clipx.svg
        small_bg = Image.new("RGBA", (55, 58), (20, 22, 28, 255))
        small_icon = render_svg(ICON_SVG, 40, 40, tmp / "small.png")
        small_bg.alpha_composite(small_icon, ((55 - 40) // 2, (58 - 40) // 2))
        small_bg.convert("RGB").save(OUT / "wizard-small.bmp", format="BMP")

    print("Generated clipx.ico, wizard-sidebar.bmp, and wizard-small.bmp")


if __name__ == "__main__":
    main()
