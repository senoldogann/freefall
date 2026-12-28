# /// script
# requires-python = ">=3.9"
# dependencies = ["pillow==11.3.0"]
# ///
"""Turns the drawing of a look into an app icon that iOS lights, tints and makes clear by itself.

usage: uv run tools/looks/icons.py [look...]

Reads ios/Looks/Icons/<look>/icon.json and the SVG layers next to it, each 1024 by 1024 and in any colour:

    {
      "background": ["2B343B", "14171A"],       from the top to the bottom, or one colour
      "dark": ["1B2024", "0B0D0F"],             optional; otherwise the dark ground of iOS
      "layers": [                               from the front to the back, four at most
        {"file": "needle.svg", "color": "FF5A1F", "dark": "FF7A45", "tinted": 1.0}
      ]
    }

`dark` of a layer is optional. `tinted` is how bright the layer is, 0 to 1, where iOS takes the colours away. Only shapes are
left there, so every look needs a silhouette of its own.

A look that is a thing of its own shows a picture of it instead. `swift run LooksShots emblems` in ios/Looks takes the pictures, at rest
and while somebody speaks, and this cuts a square of `side` around `x` and `y` out of one, all of them parts of the whole:

    {"picture": "listening", "x": 0.5, "y": 0.5, "side": 1.0, "badge": {"x": 0.5, "y": 0.5, "side": 0.6}}

The square of `badge`, mostly a smaller one, stands for the look in the Dynamic Island.

Writes ios/App/Icons/<name>.icon for Xcode, one or two pictures for the page "Görünüm", and a sheet with all six appearances into
~/Library/Caches/freefall/looks-work/shots/<look>/icon.png. Xcode finds a new icon by itself.
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Dict, List, Union

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SOURCES = ROOT / "ios/Looks/Icons"
ICONS = ROOT / "ios/App/Icons"
PICTURES = ROOT / "ios/Looks/Sources/Looks/Previews.xcassets"
SHOTS = Path.home() / "Library/Caches/freefall/looks-work/shots"
EMBLEMS = Path.home() / "Library/Caches/freefall/looks-work/emblems"
# an icon is 64 points wide on the largest iPhone, three pixels each; iOS shows it larger in the settings and while it is moved
ICON_PIXELS = 512
BADGE_PIXELS = 144
TOOL = "/Applications/Xcode.app/Contents/Applications/Icon Composer.app/Contents/Executables/ictool"

# the icon the app comes with; every other look has an alternate one
FIRST = "altimeter"
APPEARANCES = ["Default", "Dark", "ClearLight", "ClearDark", "TintedLight", "TintedDark"]


def color(hex_code: str) -> str:
    return "extended-srgb:" + ",".join(f"{int(hex_code[i:i + 2], 16) / 255:.5f}" for i in (0, 2, 4)) + ",1.00000"


def ground(colors: Union[str, List[str]]) -> Dict:
    if isinstance(colors, str):
        return {"solid": color(colors)}
    return {"linear-gradient": [color(code) for code in colors], "orientation": {"start": {"x": 0.5, "y": 0}, "stop": {"x": 0.5, "y": 1}}}


def group(layer: Dict) -> Dict:
    fills = [{"value": {"solid": color(layer["color"])}}, {"appearance": "tinted", "value": {"solid": f"extended-gray:{layer['tinted']:.5f},1.00000"}}]
    if "dark" in layer:
        fills.insert(1, {"appearance": "dark", "value": {"solid": color(layer["dark"])}})
    name = Path(layer["file"]).stem
    return {
        "name": name,
        "layers": [{"name": name, "image-name": layer["file"], "glass": True, "fill-specializations": fills}],
        "lighting": "individual", "specular": True, "shadow": {"kind": "neutral", "opacity": 0.4}, "translucency": {"enabled": False, "value": 0.5},
    }


def icon_file(recipe: Dict) -> Dict:
    dark = ground(recipe["dark"]) if "dark" in recipe else "system-dark"
    return {
        "fill-specializations": [{"value": ground(recipe["background"])}, {"appearance": "dark", "value": dark}],
        "groups": [group(layer) for layer in recipe["layers"]],
        "supported-platforms": {"squares": ["iOS"]},
    }


def emblem(look: str, picture: str, square: Dict, pixels: int) -> Image.Image:
    whole = Image.open(EMBLEMS / f"{look}-{picture}.png").convert("RGB")
    side = square["side"] * whole.width
    left, top = square["x"] * whole.width - side / 2, square["y"] * whole.height - side / 2
    if min(left, top) < -0.5 or max(left, top) + side > whole.width + 0.5:
        raise SystemExit(f"{look}: the square reaches beyond the picture")
    return whole.resize((pixels, pixels), Image.LANCZOS, box=(max(left, 0), max(top, 0), min(left + side, whole.width), min(top + side, whole.height)))


def picture_file() -> Dict:
    layer = {"name": "picture", "image-name": "picture.png", "glass": False, "position": {"scale": 1024 / ICON_PIXELS, "translation-in-points": [0, 0]}}
    return {
        "fill": {"solid": color("000000")},
        "groups": [{"name": "picture", "layers": [layer], "shadow": {"kind": "none", "opacity": 0}, "specular": False, "translucency": {"enabled": False, "value": 0.5}}],
        "supported-platforms": {"squares": ["iOS"]},
    }


def build_picture(look: str, recipe: Dict) -> Path:
    target = ICONS / f"Icon-{look}.icon"
    shutil.rmtree(target, ignore_errors=True)
    (target / "Assets").mkdir(parents=True)
    emblem(look, recipe["picture"], recipe, ICON_PIXELS).save(target / "Assets/picture.png", optimize=True)
    (target / "icon.json").write_text(json.dumps(picture_file(), indent=2) + "\n")
    return target


def write_badge(look: str, recipe: Dict) -> None:
    folder = PICTURES / f"badge.{look}.imageset"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    emblem(look, recipe["picture"], recipe["badge"], BADGE_PIXELS).save(folder / f"badge-{look}.png", optimize=True)
    contents = {"images": [{"idiom": "universal", "filename": f"badge-{look}.png"}], "info": {"author": "xcode", "version": 1}}
    (folder / "Contents.json").write_text(json.dumps(contents, indent=1) + "\n")


def build(look: str) -> Path:
    source = SOURCES / look
    recipe = json.loads((source / "icon.json").read_text())
    if "picture" in recipe:
        write_badge(look, recipe)
        return build_picture(look, recipe)
    if len(recipe["layers"]) > 4:
        raise SystemExit(f"{look}: {len(recipe['layers'])} layers, but iOS shows four at most")
    target = ICONS / (("AppIcon" if look == FIRST else f"Icon-{look}") + ".icon")
    shutil.rmtree(target, ignore_errors=True)
    (target / "Assets").mkdir(parents=True)
    for layer in recipe["layers"]:
        shutil.copy(source / layer["file"], target / "Assets")
    (target / "icon.json").write_text(json.dumps(icon_file(recipe), indent=2) + "\n")
    return target


def render(icon: Path, appearance: str, points: int, scale: int, target: Path) -> Path:
    target.parent.mkdir(parents=True, exist_ok=True)
    command = [TOOL, str(icon), "--export-image", "--output-file", str(target), "--platform", "iOS", "--rendition", appearance]
    done = subprocess.run(command + ["--width", str(points), "--height", str(points), "--scale", str(scale)], capture_output=True, text=True)
    if done.returncode or not target.exists():
        raise SystemExit(f"{icon.name} in {appearance}: {done.stdout}{done.stderr}")
    return target


def write_pictures(look: str, icon: Path) -> None:
    """In the size of the page, because an app cannot get at the pictures inside its icons. A dark one only where it is another picture."""
    folder = PICTURES / f"icon.{look}.imageset"
    shutil.rmtree(folder, ignore_errors=True)
    images = []
    for appearance, extra in (("Default", {}), ("Dark", {"appearances": [{"appearance": "luminosity", "value": "dark"}]})):
        file = render(icon, appearance, 44, 3, folder / f"{look}-{appearance.lower()}.png")
        picture = Image.open(file)
        # Pillow keeps 8 of the 16 bits, a quarter of the size
        picture.save(file, optimize=True, icc_profile=picture.info.get("icc_profile"))
        if images and file.read_bytes() == (folder / images[0]["filename"]).read_bytes():
            file.unlink()
        else:
            images.append({"idiom": "universal", "filename": file.name, **extra})
    contents = {"images": images, "info": {"author": "xcode", "version": 1}}
    (folder / "Contents.json").write_text(json.dumps(contents, indent=1) + "\n")


def write_sheet(look: str, icon: Path) -> Path:
    size, gap = 360, 30
    sheet = Image.new("RGB", (3 * size + 4 * gap, 2 * size + 3 * gap), (96, 128, 140))
    for index, appearance in enumerate(APPEARANCES):
        picture = Image.open(render(icon, appearance, size // 2, 2, SHOTS / look / f"icon-{appearance}.png")).convert("RGBA")
        column, row = index // 2, index % 2
        sheet.paste(picture, (gap + column * (size + gap), gap + row * (size + gap)), picture)
        (SHOTS / look / f"icon-{appearance}.png").unlink()
    target = SHOTS / look / "icon.png"
    sheet.save(target)
    return target


def main(wanted: List[str]) -> None:
    for look in wanted or sorted(folder.name for folder in SOURCES.iterdir() if (folder / "icon.json").exists()):
        icon = build(look)
        write_pictures(look, icon)
        print(f"{icon.relative_to(ROOT)}, all six appearances in {write_sheet(look, icon)}")


if __name__ == "__main__":
    main(sys.argv[1:])
