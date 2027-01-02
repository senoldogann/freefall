# /// script
# requires-python = ">=3.9"
# dependencies = ["pillow==11.3.0"]
# ///
"""Builds the README pictures from `LooksShots english story` and `LooksShots english wall`.

usage: uv run tools/looks/readme.py

Writes docs/pictures/screens.webp (2400x1260), docs/pictures/screens-narrow.webp (1000x1967),
and docs/pictures/looks.webp (2000x883).
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
WORK = Path.home() / "Library/Caches/freefall/looks-work"
STORY = WORK / "story-english"
WALL = WORK / "wall-english"
OUT = ROOT / "docs/pictures"

# Four screens of the story: new chat (dark), working with steps & pictures (light), answer with table (dark), paying card with written reply (light)
STORY_FILES = ["new-dark.png", "working-light.png", "answer-dark.png", "asking-light.png"]

# A balanced mix of light and dark looks for the angled wall
WALL_ORDER = [
    ["marble", "studio", "hologram", "sand", "aurora", "glow", "orbit", "obsidian"],
    ["lamp", "glacier", "kinetic", "liquid", "altimeter", "silk", "capsule", "tiles"],
    ["drop", "ceramic", "ink", "poster", "prism", "marble", "editorial", "hud"],
    ["eclipse", "vermilion", "thumb", "sapphire", "mercury", "strip", "dots", "titanium"],
]


def rounded_mask(size: tuple[int, int], radius: float, scale: int = 2) -> Image.Image:
    sw, sh = size[0] * scale, size[1] * scale
    mask = Image.new("L", (sw, sh), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, sw - 1, sh - 1], radius=radius * scale, fill=255)
    return mask.resize(size, Image.LANCZOS)


def framed_phone(screen_path: Path, width: int, height: int, bezel_color: tuple[int, int, int], rim_color: tuple[int, int, int]) -> Image.Image:
    """Places a phone screenshot inside an iPhone bezel with rounded corners and outer metallic rim."""
    s = 2
    pw, ph = width * s, height * s
    outer_r = round(width * 0.145 * s)
    rim_w = max(2, round(width * 0.014 * s))
    bezel_w = max(4, round(width * 0.032 * s))
    inner_r = max(4, outer_r - bezel_w)

    phone = Image.new("RGBA", (pw, ph), (0, 0, 0, 0))
    draw = ImageDraw.Draw(phone)
    # Outer metallic rim + subtle highlight edge
    draw.rounded_rectangle([0, 0, pw - 1, ph - 1], radius=outer_r, fill=(*rim_color, 255))
    draw.rounded_rectangle([rim_w, rim_w, pw - 1 - rim_w, ph - 1 - rim_w], radius=outer_r - rim_w, fill=(*bezel_color, 255))

    ix, iy = bezel_w, bezel_w
    iw, ih = pw - 2 * bezel_w, ph - 2 * bezel_w
    screen = Image.open(screen_path).convert("RGBA").resize((iw, ih), Image.LANCZOS)
    mask = Image.new("L", (iw, ih), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, iw - 1, ih - 1], radius=inner_r, fill=255)
    phone.paste(screen, (ix, iy), mask)

    return phone.resize((width, height), Image.LANCZOS)


def paste_with_shadow(canvas: Image.Image, phone: Image.Image, xy: tuple[int, int], shadow_alpha: int = 85, blur: int = 24, dy: int = 12) -> None:
    pad = blur * 2
    sw, sh = phone.width + pad * 2, phone.height + pad * 2
    shadow = Image.new("RGBA", (sw, sh), (0, 0, 0, 0))
    alpha = phone.getchannel("A").point(lambda a: int(a * shadow_alpha / 255))
    shadow.paste((0, 0, 0, 255), (pad, pad), alpha)
    shadow = shadow.filter(ImageFilter.GaussianBlur(blur))
    canvas.alpha_composite(shadow, (xy[0] - pad, xy[1] - pad + dy))
    canvas.alpha_composite(phone, xy)


def build_screens() -> None:
    rim = (245, 116, 58)
    bezel = (8, 10, 12)

    # Wide 2400x1260: 4 staggered phones matching the existing layout
    wide = Image.new("RGBA", (2400, 1260), (0, 0, 0, 0))
    positions = [(62, 62), (650, 122), (1238, 62), (1826, 122)]
    for name, pos in zip(STORY_FILES, positions):
        phone = framed_phone(STORY / name, 512, 1077, bezel, rim)
        paste_with_shadow(wide, phone, pos, shadow_alpha=72, blur=26, dy=14)
    wide.save(OUT / "screens.webp", "WEBP", quality=90, method=6)

    # Narrow 1000x1967: 2x2 grid matching the existing layout
    narrow = Image.new("RGBA", (1000, 1967), (0, 0, 0, 0))
    narrow_pos = [(42, 46), (532, 46), (42, 1024), (532, 1024)]
    for name, pos in zip(STORY_FILES, narrow_pos):
        phone = framed_phone(STORY / name, 426, 897, bezel, rim)
        paste_with_shadow(narrow, phone, pos, shadow_alpha=56, blur=20, dy=10)
    narrow.save(OUT / "screens-narrow.webp", "WEBP", quality=90, method=6)
    print("Wrote screens.webp and screens-narrow.webp")


def build_wall() -> None:
    # Tilted wall of phones on a dark ground, cropped to 2000x883 with rounded outer corners
    cw, ch = 3000, 2200
    board = Image.new("RGBA", (cw, ch), (14, 15, 18, 255))
    pw, ph = 290, 610
    gx, gy = 30, 32
    bezel = (12, 13, 16)
    rim = (46, 48, 54)

    for r, row in enumerate(WALL_ORDER):
        stagger = (pw + gx) // 2 if r % 2 == 1 else 0
        for c, look in enumerate(row):
            src = WALL / f"{look}.png"
            if not src.exists():
                raise SystemExit(f"missing {src}; run LooksShots english wall first")
            phone = framed_phone(src, pw, ph, bezel, rim)
            x = 120 + c * (pw + gx) + stagger - 120
            y = -60 + r * (ph + gy)
            paste_with_shadow(board, phone, (x, y), shadow_alpha=120, blur=16, dy=8)

    rotated = board.rotate(16, resample=Image.BICUBIC, expand=False, center=(cw / 2, ch / 2))
    out_w, out_h = 2000, 883
    left = (cw - out_w) // 2
    top = (ch - out_h) // 2 - 40
    cropped = rotated.crop((left, top, left + out_w, top + out_h))

    result = Image.new("RGBA", (out_w, out_h), (0, 0, 0, 0))
    result.paste(cropped, (0, 0), rounded_mask((out_w, out_h), radius=38))
    result.save(OUT / "looks.webp", "WEBP", quality=90, method=6)
    print("Wrote looks.webp")


if __name__ == "__main__":
    build_screens()
    build_wall()
