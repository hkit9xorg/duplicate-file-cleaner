#!/usr/bin/env python3
"""Tao icon cho Duplicate File Cleaner: hai trang tai lieu chong nhau
(file trung) + dau tick xanh (da don dep) tren nen indigo bo goc.

Chay: python3 tools/make-icons.py
Sinh src-tauri/icons/{32x32,128x128,128x128@2x,icon}.png va icon.ico.
"""
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "src-tauri" / "icons"
SIZE = 1024


def draw_icon(size: int) -> Image.Image:
    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Nen indigo bo goc, do bong nhe bang lop duoi.
    d.rounded_rectangle([24, 40, SIZE - 24, SIZE - 8], radius=200, fill=(30, 27, 75, 90))
    d.rounded_rectangle([24, 24, SIZE - 24, SIZE - 24], radius=200, fill=(79, 70, 229, 255))
    d.rounded_rectangle([24, 24, SIZE - 24, 430], radius=200, fill=(99, 102, 241, 255))
    d.rectangle([24, 300, SIZE - 24, 430], fill=(99, 102, 241, 255))

    # Trang tai lieu phia sau (ban trung, mo hon).
    d.rounded_rectangle([330, 210, 800, 800], radius=48, fill=(199, 210, 254, 255))
    # Trang tai lieu phia truoc.
    d.rounded_rectangle([220, 300, 690, 890], radius=48, fill=(255, 255, 255, 255))
    # Dong chu tren trang truoc.
    for i, width in enumerate([330, 380, 280, 350]):
        y = 430 + i * 105
        d.rounded_rectangle([300, y, 300 + width, y + 44], radius=22, fill=(165, 180, 252, 255))
    # Dong chu tren phan trang sau lo ra phia tren.
    d.rounded_rectangle([430, 248, 720, 288], radius=20, fill=(129, 140, 248, 255))

    # Vong tron xanh + dau tick o goc duoi phai.
    d.ellipse([590, 590, 920, 920], fill=(16, 185, 129, 255), outline=(255, 255, 255, 255), width=26)
    d.line([(665, 760), (735, 830), (850, 680)], fill=(255, 255, 255, 255), width=58, joint="curve")

    return img.resize((size, size), Image.LANCZOS)


def main() -> None:
    ICONS.mkdir(parents=True, exist_ok=True)
    targets = {"32x32.png": 32, "128x128.png": 128, "128x128@2x.png": 256, "icon.png": 512}
    for name, size in targets.items():
        draw_icon(size).save(ICONS / name)
        print("wrote", ICONS / name)
    ico = draw_icon(256)
    ico.save(ICONS / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    print("wrote", ICONS / "icon.ico")


if __name__ == "__main__":
    main()
