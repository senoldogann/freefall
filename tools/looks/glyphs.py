# /// script
# requires-python = ">=3.9"
# dependencies = ["fonttools==4.60.2", "skia-pathops==0.8.0.post2"]
# ///
"""Draws the signs of the app as SF Symbols, from two open icon sets.

usage: uv run tools/looks/glyphs.py

Every sign exists in both sets under the same name, once for each weight our text has, so that it grows and gets bolder with
the words next to it. `phosphor` is solid, `lucide` is drawn in heavy lines. To add a sign, add a line to GLYPHS and a case
to `Glyph` in ios/Looks/Sources/Looks/Value/Glyph.swift.
"""
import json
import re
import shutil
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path as File
from typing import Dict, List, NamedTuple, Tuple

import pathops
from fontTools.svgLib.path import parse_path

ROOT = File(__file__).resolve().parents[2]
CATALOG = ROOT / "ios/Looks/Sources/Looks/Glyphs.xcassets"
CACHE = File.home() / "Library/Caches/freefall/looks-work/glyphs"

PHOSPHOR = "https://raw.githubusercontent.com/phosphor-icons/core/2b75f3ad12b420c9504ef05df8d2564a28f8500e"
LUCIDE = "https://raw.githubusercontent.com/lucide-icons/lucide/92e9f3192b35c5ef10375626234e68bf29afde52"

# next to lighter text the system takes Regular; a scale that is missing it would draw as nothing (tried 2026-12-25)
WEIGHTS = ["Regular", "Medium", "Semibold", "Bold", "Heavy", "Black"]
# how wide a line is at each weight, and how much a solid shape grows, in units of the set's own grid
PHOSPHOR_LINE = [24.0, 25.5, 27.0, 29.0, 31.0, 33.0]
PHOSPHOR_GROWTH = [2.6, 3.2, 3.8, 4.8, 5.8, 6.8]
LUCIDE_LINE = [2.4, 2.55, 2.7, 2.9, 3.1, 3.3]


class Recipe(NamedTuple):
    kind: str
    name: str
    # simple signs can carry more ink than dense ones
    boldness: float


def solid(name: str) -> Recipe:
    return Recipe("solid", name, 1)


def line(name: str, boldness: float) -> Recipe:
    return Recipe("line", name, boldness)


def body(name: str, boldness: float) -> Recipe:
    """Lines, with every closed shape filled."""
    return Recipe("body", name, boldness)


def bust(name: str) -> Recipe:
    """A solid person whose head stands free, so that it can be read when small."""
    return Recipe("bust", name, 1)


# our name: from Phosphor, from Lucide
GLYPHS: Dict[str, Tuple[Recipe, Recipe]] = {
    "microphone": (body("microphone", 0.92), line("mic", 1)),
    "wave": (line("waveform", 1.1), line("audio-lines", 1.1)),
    "stop": (solid("stop"), body("square", 1)),
    "down": (line("arrow-down", 1.25), line("arrow-down", 1.25)),
    "question": (line("question-mark", 1.3), line("question-mark", 1.35)),
    "check": (line("check", 1.3), line("check", 1.3)),
    "exclamation": (line("exclamation-mark", 1.4), line("exclamation-mark", 1.5)),
    "warning": (solid("warning"), line("triangle-exclamation-point", 1)),
    "gear": (solid("gear-six"), line("settings", 1)),
    "send": (line("arrow-up", 1.25), line("arrow-up", 1.25)),
    "again": (line("arrow-clockwise", 1.1), line("rotate-cw", 1.1)),
    "open": (line("arrow-up-right", 1.2), line("arrow-up-right", 1.2)),
    "close": (line("x", 1.25), line("x", 1.25)),
    "plus": (line("plus", 1.25), line("plus", 1.25)),
    "minus": (line("minus", 1.25), line("minus", 1.25)),
    "forward": (line("caret-right", 1.25), line("chevron-right", 1.25)),
    "search": (line("magnifying-glass", 1.15), line("search", 1.1)),
    "play": (solid("play"), body("play", 1)),
    "pause": (solid("pause"), body("pause", 1)),
    "alarm": (solid("alarm"), line("alarm-clock", 1)),
    "timer": (solid("timer"), line("timer", 1)),
    "clock": (solid("clock"), line("clock", 1)),
    "snooze": (solid("bell-z"), line("moon-star", 1)),
    "calendar": (solid("calendar-dots"), line("calendar", 1)),
    "list": (line("list-checks", 1), line("list-checks", 1)),
    "weather": (solid("cloud-sun"), line("cloud-sun", 1)),
    "place": (solid("map-pin"), line("map-pin", 1)),
    "lock": (solid("lock-simple"), line("lock", 1)),
    "unlock": (solid("lock-simple-open"), line("lock-open", 1)),
    "shield": (solid("shield-check"), line("shield-check", 1)),
    "key": (solid("key"), line("key-round", 0.95)),
    "person": (bust("user"), line("user-round", 1)),
    "hand": (solid("hand-palm"), line("hand", 1)),
    "brain": (solid("brain"), line("brain", 0.85)),
    "memory": (solid("bookmark"), line("bookmark", 1)),
    "voice": (solid("speaker-high"), line("volume-2", 1)),
    "palette": (solid("palette"), line("palette", 0.95)),
    "button": (solid("hand-tap"), line("pointer", 1)),
    "camera": (solid("camera"), line("camera", 1)),
    "picture": (solid("image"), line("image", 1)),
    "file": (solid("file-text"), line("file-text", 1)),
    "switches": (solid("toggle-right"), line("toggle-right", 1)),
    "phone": (solid("device-mobile"), line("smartphone", 1)),
    "mac": (solid("desktop"), line("monitor", 1)),
    "bolt": (solid("lightning"), line("zap", 1)),
    "globe": (solid("globe"), line("globe", 0.95)),
    "vault": (solid("lock-key"), line("lock-keyhole", 1)),
    "house": (solid("house-simple"), line("house", 1)),
    "car": (solid("car-simple"), line("car", 1)),
    "shirt": (solid("t-shirt"), line("shirt", 1)),
    "eye": (solid("eye"), line("eye", 1)),
    "pencil": (solid("pencil-simple"), line("pencil", 1)),
    "keyboard": (solid("keyboard"), line("keyboard", 1)),
    "trash": (solid("trash"), line("trash", 1)),
    "history": (line("clock-counter-clockwise", 1.05), line("rotate-ccw-clock", 1.05)),
    "copy": (line("copy", 1), line("copy", 1)),
    "unfold": (line("caret-down", 1.25), line("chevron-down", 1.25)),
    "fold": (line("caret-up", 1.25), line("chevron-up", 1.25)),
    "chat": (solid("chat-text"), line("message-square", 1)),
    "compose": (line("note-pencil", 1), line("square-pen", 1)),
    "more": (solid("dots-three-outline"), body("ellipsis", 1)),
    "folder": (solid("folder"), line("folder", 1)),
    "star": (solid("star"), body("star", 1)),
    "starOutline": (line("star", 1), line("star", 1)),
    # a chat: the way back, and the picture of its steps
    "back": (line("caret-left", 1.25), line("chevron-left", 1.25)),
    "route": (line("path", 1), line("route", 1)),
}


def source(address: str) -> ET.Element:
    kept = CACHE / re.sub(r"[^A-Za-z0-9.]+", "-", address.split("//")[1])
    if not kept.exists():
        kept.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(address, timeout=30) as answer:
            kept.write_bytes(answer.read())
    return ET.fromstring(kept.read_text())


def outline(shape: ET.Element) -> Tuple[pathops.Path, bool]:
    """The path of an SVG shape, and whether it is closed."""
    kind = shape.tag.split("}")[-1]
    value = lambda key: float(shape.get(key, "0"))
    if kind == "path":
        d = shape.get("d", "")
    elif kind == "line":
        d = f"M{value('x1')} {value('y1')}L{value('x2')} {value('y2')}"
    elif kind in ("polyline", "polygon"):
        d = "M" + " ".join(shape.get("points", "").replace(",", " ").split()) + ("Z" if kind == "polygon" else "")
    elif kind in ("circle", "ellipse"):
        x, y = value("cx"), value("cy")
        rx, ry = (value("r"), value("r")) if kind == "circle" else (value("rx"), value("ry"))
        d = f"M{x - rx} {y}A{rx} {ry} 0 1 1 {x + rx} {y}A{rx} {ry} 0 1 1 {x - rx} {y}Z"
    elif kind == "rect":
        x, y, w, h = value("x"), value("y"), value("width"), value("height")
        r = min(float(shape.get("rx", shape.get("ry", "0"))), w / 2, h / 2)
        d = f"M{x + r} {y}h{w - 2 * r}a{r} {r} 0 0 1 {r} {r}v{h - 2 * r}a{r} {r} 0 0 1 {-r} {r}h{-(w - 2 * r)}a{r} {r} 0 0 1 {-r} {-r}v{-(h - 2 * r)}a{r} {r} 0 0 1 {r} {-r}Z"
    else:
        raise ValueError(f"cannot draw <{kind}>")
    path = pathops.Path()
    parse_path(d, path.getPen(glyphSet=None))
    return path, d.rstrip()[-1:] in "zZ"


def union(paths: List[pathops.Path]) -> pathops.Path:
    whole = pathops.Path()
    for path in paths:
        whole = pathops.op(whole, path, pathops.PathOp.UNION, fix_winding=True)
    return whole


def stroked(path: pathops.Path, width: float) -> pathops.Path:
    copy = pathops.Path(path)
    copy.stroke(width, pathops.LineCap.ROUND_CAP, pathops.LineJoin.ROUND_JOIN, 4)
    # Skia draws round ends as conics, which SVG does not have; the error grows with the set's grid
    copy.convertConicsToQuads(width / 250)
    return copy


def drawn(shapes: List[Tuple[pathops.Path, bool, bool]], width: float, usual: float, fills: bool) -> pathops.Path:
    """Shapes as (path, is closed, is only a dot), drawn in lines of this width."""
    parts = []
    for path, is_closed, is_dot in shapes:
        if is_dot:
            parts += [path, stroked(path, max((width - usual) * 0.6, 0.01))]
        else:
            parts.append(stroked(path, width))
            if fills and is_closed:
                parts.append(path)
    return union(parts)


def grown(path: pathops.Path, by: float) -> pathops.Path:
    """A solid shape that is bolder outside, while what is cut out of it stays as it is."""
    contours = [pathops.Path(contour) for contour in path.contours]
    outer = [c for c in contours if not any(o is not c and is_inside(c, o) for o in contours)]
    # what lies in a hole, like the block in a battery, is an outer shape again
    nested = [c for c in contours if sum(1 for o in contours if o is not c and is_inside(c, o)) == 2]
    shape = pathops.Path(path)
    shape.simplify(fix_winding=True)
    return union([shape] + [stroked(c, by * 2) for c in outer + nested]) if by > 0 else shape


def with_free_head(person: pathops.Path) -> pathops.Path:
    def disc(radius: float) -> pathops.Path:
        return outline(ET.Element("circle", cx="128", cy="88", r=str(radius)))[0]

    shoulders = pathops.op(person, disc(84), pathops.PathOp.DIFFERENCE, fix_winding=True)
    return union([shoulders, disc(60)])


def is_inside(a: pathops.Path, b: pathops.Path) -> bool:
    left, top, right, bottom = b.bounds
    return all(left <= x <= right and top <= y <= bottom for x, y in a.points) and b.contains(next(iter(a.points)))


def data(path: pathops.Path, scale: float) -> str:
    def at(point: Tuple[float, float]) -> str:
        return f"{round(point[0] * scale, 1):g} {round(point[1] * scale, 1):g}"

    verb = pathops.PathVerb
    letters = {verb.MOVE: "M", verb.LINE: "L", verb.QUAD: "Q", verb.CUBIC: "C", verb.CLOSE: "Z"}
    return "".join(letters[kind] + " ".join(at(point) for point in points) for kind, points in path)


def template(name: str, weights: List[pathops.Path], box: float) -> str:
    """An SF Symbols template with every weight at the three scales iOS has."""
    cap_height, step, width = 70, 200, 200 * len(WEIGHTS)
    rows = {"S": (146, 96), "M": (346, 123), "L": (546, 157)}
    lines = [f'<path id="{kind}-{row}" d="M0 {y - rise}l{width} 0"/>' for row, (y, _) in rows.items() for kind, rise in (("Baseline", 0), ("Capline", cap_height))]
    shapes, symbols = [], []
    for index, (weight, path) in enumerate(zip(WEIGHTS, weights)):
        shapes.append(f'<path id="{weight}" d="{data(path, 128 / box)}"/>')
        left, _, right, _ = path.bounds
        for row, (y, size) in rows.items():
            dx, dy = step * (index + 0.5) - size / 2, y - cap_height / 2 - size / 2
            for side, x in (("left", left * size / box + dx - 4), ("right", right * size / box + dx + 4)):
                lines.append(f'<path id="{side}-margin-{weight}-{row}" d="M{x:.2f} {y - 90}l0 110"/>')
            symbols.append(f'<g id="{weight}-{row}" transform="translate({dx:g} {dy:g}) scale({size / 128:.4g})"><use href="#{weight}"/></g>')
    return "\n".join([
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="600">',
        f'<g id="Notes"><text id="template-version" x="10" y="590">Template v.3.0</text><text x="200" y="590">{name}</text></g>',
        "<defs>", *shapes, "</defs>",
        '<g id="Guides" stroke="#27aae1" stroke-width="0.5">', *lines, "</g>", '<g id="Symbols">', *symbols, "</g>", "</svg>", "",
    ])


def phosphor(recipe: Recipe) -> List[pathops.Path]:
    if recipe.kind in ("solid", "bust"):
        picture = source(f"{PHOSPHOR}/assets/fill/{recipe.name}-fill.svg")
        path = union([outline(shape)[0] for shape in picture])
        return [grown(with_free_head(path) if recipe.kind == "bust" else path, by) for by in PHOSPHOR_GROWTH]
    picture = source(f"{PHOSPHOR}/raw/bold/{recipe.name}-bold.svg")
    shapes = [(*outline(s), s.get("stroke") is None) for s in picture if not (s.get("fill") == "none" and s.get("stroke") is None)]
    return [drawn(shapes, width * recipe.boldness, 24, recipe.kind == "body") for width in PHOSPHOR_LINE]


def lucide(recipe: Recipe) -> List[pathops.Path]:
    shapes = [(*outline(shape), False) for shape in source(f"{LUCIDE}/icons/{recipe.name}.svg")]
    return [drawn(shapes, width * recipe.boldness, 2, recipe.kind == "body") for width in LUCIDE_LINE]


def write(name: str, picture: str) -> None:
    folder = CATALOG / f"{name}.symbolset"
    folder.mkdir(parents=True)
    (folder / f"{name}.svg").write_text(picture)
    contents = {"info": {"author": "xcode", "version": 1}, "symbols": [{"filename": f"{name}.svg", "idiom": "universal"}]}
    (folder / "Contents.json").write_text(json.dumps(contents, indent=1) + "\n")


def main() -> None:
    for old in CATALOG.glob("*.symbolset"):
        shutil.rmtree(old)
    CATALOG.mkdir(parents=True, exist_ok=True)
    (CATALOG / "Contents.json").write_text(json.dumps({"info": {"author": "xcode", "version": 1}}, indent=1) + "\n")
    for name, (one, other) in GLYPHS.items():
        write(f"phosphor.{name}", template(name, phosphor(one), 256))
        write(f"lucide.{name}", template(name, lucide(other), 25))
    print(f"{len(GLYPHS)} signs in 2 sets")


if __name__ == "__main__":
    main()
