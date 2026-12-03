"""Freehold app-icon options: writes one SVG per icon and a side-by-side board.

python gen.py  ->  out/<option>-<tool>.svg, board.svg
All shapes are fills (no strokes, no live text in the marks) so they import cleanly.
"""
import math, os

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "out")
os.makedirs(OUT, exist_ok=True)

INK, PAPER = "#0b0b0c", "#efe9dc"
TOOLS = [  # (key, label, colour from the current tile)
    ("suite", "Freehold", INK),
    ("vector", "Vector", "#e8573f"),
    ("photo", "Photo", "#2f7bf5"),
    ("film", "Film", "#8b5cf6"),
    ("sound", "Sound", "#14a9c4"),
    ("design", "Design", "#7bb51c"),
]


def circle(cx, cy, r):
    return (f"M{cx - r} {cy}a{r} {r} 0 1 0 {2 * r} 0a{r} {r} 0 1 0 {-2 * r} 0Z")


def rect(x0, y0, x1, y1):
    return f"M{x0} {y0}H{x1}V{y1}H{x0}Z"


def poly(pts):
    return "M" + "L".join(f"{x:.1f} {y:.1f}" for x, y in pts) + "Z"


def ngon(cx, cy, r, n, rot=0):
    return poly([(cx + r * math.cos(rot + 2 * math.pi * i / n),
                  cy + r * math.sin(rot + 2 * math.pi * i / n)) for i in range(n)])


# Each glyph: one even-odd path in a 512 box, centred on 256,256.
GLYPH = {
    # A block F built like a surveyed plot: stem, two arms, and a stake point at the foot.
    "suite": rect(176, 120, 360, 180) + rect(176, 180, 240, 352) + rect(240, 228, 330, 286)
             + poly([(176, 352), (240, 352), (208, 400)]),
    # Pen nib with slit and breather hole.
    "vector": poly([(256, 108), (356, 250), (306, 404), (206, 404), (156, 250)])
              + rect(248, 160, 264, 274) + circle(256, 296, 20),
    # Lens ring with a hexagonal aperture.
    "photo": circle(256, 256, 140) + circle(256, 256, 98) + ngon(256, 256, 58, 6, math.pi / 6),
    # A film frame with sprocket holes.
    "film": rect(124, 148, 388, 364) + rect(160, 212, 352, 300)
            + "".join(rect(146 + i * 46, 168, 174 + i * 46, 192) for i in range(5))
            + "".join(rect(146 + i * 46, 320, 174 + i * 46, 344) for i in range(5)),
    # Waveform bars.
    "sound": "".join(rect(116 + i * 42, 256 - h / 2, 144 + i * 42, 256 + h / 2)
                     for i, h in enumerate([84, 164, 244, 300, 204, 124, 64])),
    # A page with a picture block and text lines.
    "design": rect(148, 108, 364, 404) + rect(182, 142, 330, 246)
              + rect(182, 272, 330, 290) + rect(182, 306, 330, 324) + rect(182, 340, 282, 358),
}


def glyph(key, fill, tf=""):
    t = f' transform="{tf}"' if tf else ""
    return f'<path fill="{fill}" fill-rule="evenodd"{t} d="{GLYPH[key]}"/>'


def scale_about(s, dy=0):
    return f"translate({256 - 256 * s} {256 - 256 * s + dy}) scale({s})"


TILE = "M112 0H400Q512 0 512 112V400Q512 512 400 512H112Q0 512 0 400V112Q0 0 112 0Z"


# --- the four directions -------------------------------------------------------------------

def deed(key, col):
    """A: colour tile with a folded deed corner: the title you hold outright."""
    tile = "M112 0H352L512 160V400Q512 512 400 512H112Q0 512 0 400V112Q0 0 112 0Z"
    fold = "M352 0V124Q352 160 388 160H512Z"
    paper = PAPER
    return (f'<path fill="{col}" d="{tile}"/>'
            f'<path fill="{INK}" fill-opacity="0.28" d="{fold}"/>'
            + glyph(key, paper, scale_about(0.86, 12)))


def survey(key, col):
    """B: paper tile, ink survey corner marks, glyph in the tool colour: your plot, marked out."""
    marks = ""
    L, T, I = 84, 22, 60  # arm length, thickness, inset
    for sx, sy in [(0, 0), (1, 0), (0, 1), (1, 1)]:
        x = I if sx == 0 else 512 - I
        y = I if sy == 0 else 512 - I
        dx = 1 if sx == 0 else -1
        dy = 1 if sy == 0 else -1
        marks += rect(min(x, x + dx * L), min(y, y + dy * T), max(x, x + dx * L), max(y, y + dy * T))
        marks += rect(min(x, x + dx * T), min(y, y + dy * L), max(x, x + dx * T), max(y, y + dy * L))
    gcol = INK if key == "suite" else col
    return (f'<path fill="{PAPER}" d="{TILE}"/>'
            f'<path fill="{INK}" d="{marks}"/>'
            + glyph(key, gcol, scale_about(0.78)))


def ink(key, col):
    """C: ink tile, glyph and a baseline bar in the tool colour: a pro-tool dark set."""
    gcol = PAPER if key == "suite" else col
    bar = "M0 448H512V400Q512 512 400 512H112Q0 512 0 400Z"
    return (f'<path fill="{INK}" d="{TILE}"/>'
            f'<path fill="{gcol}" d="{bar}"/>'
            + glyph(key, gcol, scale_about(0.80, -16)))


def seal(key, col):
    """D: colour tile with a paper seal ring around the glyph: a stamped title."""
    ring = circle(256, 256, 214) + circle(256, 256, 190)
    tile_col = col
    return (f'<path fill="{tile_col}" d="{TILE}"/>'
            f'<path fill="{PAPER}" fill-rule="evenodd" d="{ring}"/>'
            + glyph(key, PAPER, scale_about(0.70)))


OPTIONS = [
    ("A", "Deed corner", "Colour tile, folded corner: the title deed you hold.", deed),
    ("B", "Survey marks", "Paper tile, corner stakes: your plot, marked out.", survey),
    ("C", "Ink block", "Dark tile, colour glyph and baseline: a pro-tool set.", ink),
    ("D", "Seal", "Colour tile, paper ring: a stamped title.", seal),
]

# --- write ---------------------------------------------------------------------------------

def icon_svg(body):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">{body}</svg>\n'


for code, _, _, fn in OPTIONS:
    for key, _, col in TOOLS:
        with open(os.path.join(OUT, f"{code}-{key}.svg"), "w", encoding="utf-8") as f:
            f.write(icon_svg(fn(key, col)))

BIG, GAP, ROWH, LEFT, TOP = 180, 32, 300, 48, 150
W = LEFT + 6 * (BIG + GAP) + 220
H = TOP + len(OPTIONS) * ROWH + 20
font = 'font-family="Inter, Liberation Sans, sans-serif"'
parts = [f'<rect width="{W}" height="{H}" fill="#f6f4ef"/>',
         f'<text x="{LEFT}" y="70" {font} font-size="34" font-weight="700" fill="{INK}">Freehold app icons: four directions</text>',
         f'<text x="{LEFT}" y="108" {font} font-size="18" fill="#55524c">Suite mark plus five tools at full size; right: Vector at 48 and 24 px. Tool colours kept from the current icons.</text>']
for r, (code, name, blurb, fn) in enumerate(OPTIONS):
    y = TOP + r * ROWH
    parts.append(f'<text x="{LEFT}" y="{y + 26}" {font} font-size="22" font-weight="700" fill="{INK}">{code}  {name}</text>')
    parts.append(f'<text x="{LEFT + 260}" y="{y + 26}" {font} font-size="16" fill="#55524c">{blurb}</text>')
    for i, (key, label, col) in enumerate(TOOLS):
        x = LEFT + i * (BIG + GAP)
        s = BIG / 512
        parts.append(f'<g id="{code}-{key}" transform="translate({x} {y + 48}) scale({s:.6f})">{fn(key, col)}</g>')
        parts.append(f'<text x="{x + BIG / 2}" y="{y + 48 + BIG + 26}" text-anchor="middle" {font} font-size="15" fill="#55524c">{label}</text>')
    sx = LEFT + 6 * (BIG + GAP) + 8
    for sz, off in [(48, 0), (24, 64)]:
        parts.append(f'<g transform="translate({sx + off} {y + 48 + (BIG - sz) / 2}) scale({sz / 512:.6f})">{fn("vector", "#e8573f")}</g>')
        parts.append(f'<g transform="translate({sx + off + 100} {y + 48 + (BIG - sz) / 2}) scale({sz / 512:.6f})">{fn("photo", "#2f7bf5")}</g>')

with open(os.path.join(HERE, "board.svg"), "w", encoding="utf-8") as f:
    f.write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">'
            + "".join(parts) + "</svg>\n")
print("wrote", OUT, "and board.svg", W, H)
