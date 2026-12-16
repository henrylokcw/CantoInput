#!/usr/bin/env python3
"""
Generate crisp Windows 11 Fluent icons for CantoInput featuring the '廣' character:
  - assets/CantoInput.ico   (Start Menu, Installer, Settings app, TIP profile icon)
  - assets/CantoMode.ico    (Taskbar input-mode indicator: '廣')
  - assets/EngMode.ico      (Taskbar input-mode indicator: '英')
  - assets/CantoInput.png   (256x256 app logo for WinUI 3 Settings)
"""

import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

FONT_CANDIDATES = [
    "/tmp/NotoSansHK.ttf",
    "C:/Windows/Fonts/msjhbd.ttc",
    "C:/Windows/Fonts/msjh.ttc",
]


def find_font(size: int) -> ImageFont.FreeTypeFont:
    for p in FONT_CANDIDATES:
        if Path(p).exists():
            font = ImageFont.truetype(p, size)
            try:
                font.set_variation_by_axes([600])  # SemiBold
            except Exception:
                pass
            return font
    raise RuntimeError("No CJK font found for generating '廣' icons")


def render_tile_icon(char: str, size: int) -> Image.Image:
    # Supersample 4x for razor-sharp anti-aliasing
    scale = 4
    s = size * scale
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    # Windows 11 Fluent rounded-square tile with subtle vertical gradient
    pad = int(s * 0.06)
    radius = int(s * 0.22)

    # Gradient mask
    grad = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    gdraw = ImageDraw.Draw(grad)
    top_rgb = (0, 120, 212)      # Windows 11 Accent Blue (#0078D4)
    bot_rgb = (0, 90, 158)       # Deeper Fluent Blue (#005A9E)
    for y in range(pad, s - pad):
        t = (y - pad) / max(1, (s - 2 * pad - 1))
        r = int(top_rgb[0] * (1 - t) + bot_rgb[0] * t)
        g = int(top_rgb[1] * (1 - t) + bot_rgb[1] * t)
        b = int(top_rgb[2] * (1 - t) + bot_rgb[2] * t)
        gdraw.line([(pad, y), (s - pad, y)], fill=(r, g, b, 255))

    mask = Image.new("L", (s, s), 0)
    mdraw = ImageDraw.Draw(mask)
    mdraw.rounded_rectangle([pad, pad, s - pad - 1, s - pad - 1], radius=radius, fill=255)
    img.paste(grad, (0, 0), mask)

    # Subtle 1px inner highlight border
    draw.rounded_rectangle(
        [pad, pad, s - pad - 1, s - pad - 1],
        radius=radius,
        outline=(255, 255, 255, 45),
        width=max(2, scale),
    )

    # Centered '廣' glyph
    font = find_font(int(s * 0.60))
    bbox = draw.textbbox((0, 0), char, font=font)
    tw = bbox[2] - bbox[0]
    th = bbox[3] - bbox[1]
    tx = (s - tw) / 2 - bbox[0]
    ty = (s - th) / 2 - bbox[1] - s * 0.01
    draw.text((tx, ty), char, font=font, fill=(255, 255, 255, 255))

    return img.resize((size, size), Image.Resampling.LANCZOS)


def render_tray_glyph(char: str, size: int) -> Image.Image:
    """Clean transparent glyph matching Windows 11 taskbar 'NLD' / '中' style."""
    scale = 4
    s = size * scale
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    font = find_font(int(s * 0.80))
    bbox = draw.textbbox((0, 0), char, font=font)
    tw = bbox[2] - bbox[0]
    th = bbox[3] - bbox[1]
    tx = (s - tw) / 2 - bbox[0]
    ty = (s - th) / 2 - bbox[1]
    # Crisp white glyph with subtle dark outline so it stays legible on both Dark & Light taskbars
    stroke_w = max(2, int(s * 0.025))
    draw.text(
        (tx, ty),
        char,
        font=font,
        fill=(255, 255, 255, 255),
        stroke_width=stroke_w,
        stroke_fill=(24, 24, 24, 140),
    )
    return img.resize((size, size), Image.Resampling.LANCZOS)


def save_ico(images: list[Image.Image], out_path: Path):
    out_path.parent.mkdir(parents=True, exist_ok=True)
    images[-1].save(
        out_path,
        format="ICO",
        sizes=[(im.width, im.height) for im in images],
        append_images=images[:-1],
    )


def main():
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("assets")
    out_dir.mkdir(parents=True, exist_ok=True)

    tile_sizes = [16, 20, 24, 32, 48, 64, 128, 256]
    tile_imgs = [render_tile_icon("廣", sz) for sz in tile_sizes]
    save_ico(tile_imgs, out_dir / "CantoInput.ico")
    tile_imgs[-1].save(out_dir / "CantoInput.png", format="PNG")

    tray_sizes = [16, 20, 24, 32, 48]
    canto_tray = [render_tray_glyph("廣", sz) for sz in tray_sizes]
    save_ico(canto_tray, out_dir / "CantoMode.ico")

    eng_tray = [render_tray_glyph("英", sz) for sz in tray_sizes]
    save_ico(eng_tray, out_dir / "EngMode.ico")

    print(f"Generated icons in {out_dir}")


if __name__ == "__main__":
    main()
