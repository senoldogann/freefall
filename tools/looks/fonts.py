# /// script
# requires-python = ">=3.9"
# dependencies = ["fonttools==4.60.2", "skia-pathops==0.8.0.post2"]
# ///
"""Cuts the open font families of the app out of their large variable files.

usage: uv run tools/looks/fonts.py [family...]

One small file per weight, not one variable file per family: iOS writes the fonts of a Live Activity into its archive by
file and PostScript name, and embedded files count against the size it accepts. Every family is set to the proportions of
San Francisco, so that changing the family never changes a height. To add a family, add it to FAMILIES here, to `Family` in
ios/Looks/Sources/Looks/Value/Family.swift, and its files to UIAppFonts of the widgets in ios/project.yml.
"""
import copy
import sys
import urllib.parse
import urllib.request
from io import BytesIO
from pathlib import Path
from typing import Dict, List, NamedTuple, Tuple

from fontTools import subset
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.otlLib.optimize import compact
from fontTools.pens.boundsPen import BoundsPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables._g_l_y_f import Glyph, GlyphComponent, GlyphCoordinates
from fontTools.ttLib.tables.ttProgram import Program
from fontTools.varLib import instancer
from fontTools.varLib.instancer import OverlapMode

ROOT = Path(__file__).resolve().parents[2]
FONTS = ROOT / "ios/Looks/Fonts"
CACHE = Path.home() / "Library/Caches/freefall/looks-work/fonts"
GOOGLE = "https://raw.githubusercontent.com/google/fonts/{commit}/ofl/{path}"
COMMIT = "ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9"

# San Francisco, in units of the font size
CAP_HEIGHT, X_HEIGHT, ASCENT, DESCENT = 0.705, 0.526, 0.952, 0.241

WEIGHTS = {400: "Regular", 600: "SemiBold", 700: "Bold", 800: "Heavy"}

TURKISH = "ĞğİıŞşÇçÖöÜüÂâÎîÛû"
CHARACTERS = (
    [chr(code) for code in range(0x20, 0x7F)]
    + [chr(code) for code in range(0xA0, 0x100)]
    + list(TURKISH + "ŠšŽžŒœ" + "–—‘’‚“”„•…‹›€₺™←↑→↓↗−×÷")
)


class Cut(NamedTuple):
    path: str
    # the axes that stay the same in every weight
    axes: Dict[str, float]
    # where on the weight axis our four weights lie
    weights: List[float]
    # beyond matching the height of San Francisco's letters
    enlarged: float
    overlap: OverlapMode


FAMILIES: Dict[str, Cut] = {
    "Soft": Cut("googlesansflex/GoogleSansFlex[ROND,opsz,slnt,wdth,wght].ttf", {"ROND": 100, "opsz": 20, "slnt": 0, "wdth": 100}, [410, 610, 720, 850], 1, OverlapMode.REMOVE),
    "Wide": Cut("unbounded/Unbounded[wght].ttf", {}, [360, 560, 680, 840], 0.97, OverlapMode.REMOVE),
    "Poster": Cut("bigshoulders/BigShoulders[opsz,wght].ttf", {"opsz": 20}, [520, 720, 820, 900], 1.13, OverlapMode.REMOVE),
    "Cockpit": Cut("oxanium/Oxanium[wght].ttf", {}, [420, 620, 710, 800], 1, OverlapMode.REMOVE),
    "Paper": Cut("fraunces/Fraunces[SOFT,WONK,opsz,wght].ttf", {"SOFT": 60, "WONK": 0, "opsz": 20}, [400, 600, 700, 820], 1, OverlapMode.REMOVE),
    "Dots": Cut("doto/Doto[ROND,wght].ttf", {"ROND": 100}, [720, 800, 850, 900], 1, OverlapMode.KEEP_AND_DONT_SET_FLAGS),
    "Grotesk": Cut("bricolagegrotesque/BricolageGrotesque[opsz,wdth,wght].ttf", {"opsz": 20, "wdth": 100}, [400, 600, 700, 800], 1, OverlapMode.REMOVE),
}


def fetched(path: str) -> Path:
    kept = CACHE / path.replace("/", "__")
    if not kept.exists():
        kept.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(GOOGLE.format(commit=COMMIT, path=urllib.parse.quote(path)), timeout=120) as answer:
            kept.write_bytes(answer.read())
    return kept


def with_our_letters(path: Path) -> bytes:
    """The variable font without everything the app never writes."""
    font = TTFont(path, recalcTimestamp=False)
    subsetter = subset.Subsetter(options())
    subsetter.populate(unicodes=[ord(character) for character in CHARACTERS])
    subsetter.subset(font)
    kept = BytesIO()
    font.save(kept)
    return kept.getvalue()


def cut(whole: bytes, name: str, weight: int, place: float) -> TTFont:
    recipe = FAMILIES[name]
    font = instancer.instantiateVariableFont(TTFont(BytesIO(whole), recalcTimestamp=False), {**recipe.axes, "wght": place}, overlap=recipe.overlap)
    if "STAT" in font:
        del font["STAT"]
    if "GPOS" in font:
        compact(font, 9)
    add_digits_for_countdowns(font)
    if recipe.overlap != OverlapMode.REMOVE:
        share_dots(font)
    take_proportions(font, recipe.enlarged)
    rename(font, f"Freefall {name}", weight)
    return font


def options() -> subset.Options:
    chosen = subset.Options()
    # no ligatures: in Turkish the dot of an i after an f must stay
    chosen.layout_features = ["kern", "tnum"]
    chosen.hinting = False
    chosen.name_IDs = [0, 13, 14]
    chosen.name_languages = [0x409]
    chosen.notdef_outline = True
    return chosen


def share_dots(font: TTFont) -> None:
    """Letters made of one and the same dot again and again keep only the places where it stands."""
    shapes = font["glyf"]
    dots: Dict[bytes, str] = {}
    for name in list(shapes.glyphOrder):
        letter = shapes[name]
        if letter.isComposite() or letter.numberOfContours < 2:
            continue
        places, start = [], 0
        for end in letter.endPtsOfContours:
            points, flags = letter.coordinates[start:end + 1], letter.flags[start:end + 1]
            left, top = min(x for x, _ in points), min(y for _, y in points)
            shape = bytes(repr([(x - left, y - top) for x, y in points]) + repr(bytes(flags)), "ascii")
            if shape not in dots:
                dots[shape] = f"dot{len(dots)}"
                shapes[dots[shape]] = part(points, flags, left, top)
                font["hmtx"][dots[shape]] = (0, 0)
            places.append((dots[shape], left, top))
            start = end + 1
        shapes[name] = assembled(places)
    font.setGlyphOrder(shapes.glyphOrder)


def part(points: GlyphCoordinates, flags: bytes, left: int, top: int) -> Glyph:
    glyph = Glyph()
    glyph.numberOfContours, glyph.endPtsOfContours = 1, [len(points) - 1]
    glyph.coordinates = GlyphCoordinates([(x - left, y - top) for x, y in points])
    glyph.flags, glyph.program = bytearray(flags), Program()
    glyph.program.fromBytecode(b"")
    return glyph


def assembled(places: List[Tuple[str, int, int]]) -> Glyph:
    glyph = Glyph()
    glyph.numberOfContours, glyph.components = -1, []
    for name, x, y in places:
        component = GlyphComponent()
        component.glyphName, component.x, component.y, component.flags = name, int(x), int(y), 0x4
        glyph.components.append(component)
    return glyph


def add_digits_for_countdowns(font: TTFont) -> None:
    """Digits of one width, so that a countdown does not jump. Text gets them only where it asks for them (`tnum`)."""
    letters, metrics, shapes = font.getBestCmap(), font["hmtx"], font["glyf"]
    digits = [letters[ord(digit)] for digit in "0123456789"]
    widest = max(metrics[digit][0] for digit in digits)
    features = {record.FeatureTag for record in font["GSUB"].table.FeatureList.FeatureRecord} if "GSUB" in font else set()
    if "tnum" in features or all(metrics[digit][0] == widest for digit in digits):
        return
    for digit in digits:
        width, side = metrics[digit]
        shift = (widest - width) // 2
        twin = copy.deepcopy(shapes[digit])
        twin.coordinates.translate((shift, 0))
        shapes[f"{digit}.tnum"] = twin
        twin.recalcBounds(shapes)
        metrics[f"{digit}.tnum"] = (widest, side + shift)
    font.setGlyphOrder(shapes.glyphOrder)
    rules = " ".join(f"sub {digit} by {digit}.tnum;" for digit in digits)
    addOpenTypeFeaturesFromString(font, f"feature tnum {{ {rules} }} tnum;", tables=["GSUB"])


def take_proportions(font: TTFont, enlarged: float) -> None:
    head, hhea, os2 = font["head"], font["hhea"], font["OS/2"]
    old = head.unitsPerEm
    scale = (CAP_HEIGHT / (height(font, "H") / old) + X_HEIGHT / (height(font, "x") / old)) / 2 * enlarged
    # a smaller em makes the letters larger at the same size
    head.unitsPerEm = em = round(old / scale)
    hhea.ascent = os2.sTypoAscender = os2.usWinAscent = round(ASCENT * em)
    hhea.descent = os2.sTypoDescender = -round(DESCENT * em)
    os2.usWinDescent = round(DESCENT * em)
    hhea.lineGap = os2.sTypoLineGap = 0
    os2.fsSelection |= 1 << 7


def height(font: TTFont, letter: str) -> float:
    shapes = font.getGlyphSet()
    pen = BoundsPen(shapes)
    shapes[font.getBestCmap()[ord(letter)]].draw(pen)
    return pen.bounds[3]


def rename(font: TTFont, family: str, weight: int) -> None:
    style = WEIGHTS[weight]
    names, post = font["name"], f"{family.replace(' ', '')}-{style}"
    is_basic = style in ("Regular", "Bold")
    for number, text in {
        1: family if is_basic else f"{family} {style}", 2: style if is_basic else "Regular", 3: post, 4: f"{family} {style}",
        5: "Version 1.0", 6: post, 16: family, 17: style,
    }.items():
        names.setName(text, number, 3, 1, 0x409)
    os2 = font["OS/2"]
    os2.usWeightClass = weight
    os2.fsSelection = os2.fsSelection & ~(1 << 0 | 1 << 5 | 1 << 6) | (1 << 5 if style == "Bold" else 1 << 6 if style == "Regular" else 0)
    font["head"].macStyle = 1 if style == "Bold" else 0


def main(wanted: List[str]) -> None:
    FONTS.mkdir(parents=True, exist_ok=True)
    for name in wanted or FAMILIES:
        recipe, total = FAMILIES[name], 0
        whole = with_our_letters(fetched(recipe.path))
        for (weight, style), place in zip(WEIGHTS.items(), recipe.weights):
            target = FONTS / f"Freefall{name}-{style}.ttf"
            cut(whole, name, weight, place).save(target)
            total += target.stat().st_size
        licence = fetched(f"{recipe.path.split('/')[0]}/OFL.txt").read_text()
        (FONTS / f"Freefall{name}-OFL.txt").write_text(licence)
        print(f"{name:8s} {total // 1024:4d} KB in {len(WEIGHTS)} weights, from {recipe.path.split('/')[1].split('[')[0]}")


if __name__ == "__main__":
    main(sys.argv[1:])
