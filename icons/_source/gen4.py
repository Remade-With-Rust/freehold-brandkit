"""Freehold app icons, direction J (quadrant grid), the full suite.

python gen4.py -> out/J/<tool>.svg (512 tile), out/J/<tool>-small.svg (16-32 px cut), board4.svg
"""
import math, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gen import GLYPH as G1, TILE, INK, PAPER, circle, rect, poly, ngon  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "out", "J")
os.makedirs(OUT, exist_ok=True)


def hx(c):
    return [int(c[i:i + 2], 16) for i in (1, 3, 5)]


def mix(a, b, t):
    return "#" + "".join(f"{round(x + (y - x) * t):02x}" for x, y in zip(hx(a), hx(b)))


def tri(*pts):
    return poly(pts)


def bar(x1, y1, x2, y2, w):  # a thick line as a quad
    dx, dy = x2 - x1, y2 - y1
    n = math.hypot(dx, dy)
    ox, oy = -dy / n * w / 2, dx / n * w / 2
    return poly([(x1 + ox, y1 + oy), (x2 + ox, y2 + oy), (x2 - ox, y2 - oy), (x1 - ox, y1 - oy)])


def ring(cx, cy, r0, r1):
    return circle(cx, cy, r1) + circle(cx, cy, r0)


def shrink(pts, k=0.92):
    cx = sum(p[0] for p in pts) / len(pts)
    cy = sum(p[1] for p in pts) / len(pts)
    return [(cx + (x - cx) * k, cy + (y - cy) * k) for x, y in pts]


# Each glyph is a list of even-odd paths in a 512 box, centred on 256,256, fitting a radius of ~170.
def sun():
    d = circle(256, 256, 72)
    for i in range(8):
        a = i * math.pi / 4
        c, s = math.cos(a), math.sin(a)
        px, py = -s, c
        d += poly([(256 + c * 104 + px * 22, 256 + s * 104 + py * 22),
                   (256 + c * 168, 256 + s * 168),
                   (256 + c * 104 - px * 22, 256 + s * 104 - py * 22)])
    return [d]


def cube_checker():
    top = [(256, 104), (392, 182), (256, 260), (120, 182)]
    left = [(120, 182), (256, 260), (256, 416), (120, 338)]
    right = [(256, 260), (392, 182), (392, 338), (256, 416)]
    r = shrink(right, 0.92)
    # 2x2 checker on the right face: keep two diagonal cells
    def lerp(p, q, t):
        return (p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t)
    a, b, c, d = r  # a top-left, b top-right, c bottom-right, d bottom-left
    ab, dc = lerp(a, b, .5), lerp(d, c, .5)
    ad, bc = lerp(a, d, .5), lerp(b, c, .5)
    mid = lerp(ab, dc, .5)
    cells = poly([a, ab, mid, ad]) + poly([mid, bc, c, dc])
    return [poly(shrink(top)) + poly(shrink(left)), cells + bar(*a, *b, 14) + bar(*b, *c, 14) + bar(*c, *d, 14) + bar(*d, *a, 14)]


def solid():
    hexa = ngon(256, 256, 168, 6, -math.pi / 2)
    c = (256, 256)
    v = [(256 + 168 * math.cos(-math.pi / 2 + i * math.pi / 3), 256 + 168 * math.sin(-math.pi / 2 + i * math.pi / 3)) for i in range(6)]
    # the three visible inner edges of an isometric block, cut out as paper lines
    cuts = bar(256, 256, v[3][0], v[3][1] - 8, 16) + bar(262, 256, v[1][0] - 6, v[1][1] + 4, 16) + bar(250, 256, v[5][0] + 6, v[5][1] + 4, 16)
    hole = "M206 172a50 26 0 1 0 100 0a50 26 0 1 0 -100 0Z"
    return [hexa + cuts + hole]


GLYPH = {
    "suite": [rect(168, 112, 360, 176) + rect(168, 176, 236, 400) + rect(236, 228, 330, 290)],
    "vector": [G1["vector"]],
    "photo": [G1["photo"]],
    "film": [G1["film"]],
    "sound": [G1["sound"]],
    # print layout: a two-page spread, picture and columns
    "design": [rect(100, 128, 248, 384) + rect(124, 152, 224, 250) + rect(124, 274, 224, 290) + rect(124, 310, 224, 326) + rect(124, 346, 196, 362),
               rect(264, 128, 412, 384) + rect(288, 152, 344, 360) + rect(356, 152, 388, 250) + rect(356, 274, 388, 360)],
    # UI frames: a frame and a pointer
    "fig": [rect(112, 112, 344, 344) + rect(144, 144, 312, 312),
            poly([(268, 252), (268, 424), (310, 384), (338, 442), (370, 428), (342, 370), (398, 368)])],
    # animation: a ball with onion-skin ghosts
    "ani": [circle(338, 178, 66), ring(220, 272, 30, 50), ring(132, 344, 20, 36), rect(96, 410, 416, 432)],
    # compositing: three stacked layers
    "effect": [rect(112, 112, 292, 292) + rect(134, 134, 270, 270),
               rect(166, 166, 346, 346) + rect(188, 188, 324, 324),
               rect(220, 220, 400, 400)],
    # photo library / develop: the sun
    "light": sun(),
    # texture painting: a block with a checkered face
    "texture": cube_checker(),
    # procedural materials: a node graph
    "material": [bar(170, 160, 360, 256, 22) + "", bar(170, 352, 360, 256, 22),
                 rect(112, 112, 208, 208), rect(112, 304, 208, 400), circle(360, 256, 58)],
    # solid modelling: an isometric block with a bore
    "solid": solid(),
    # drafting: set square and a crosshair
    "cad": [tri((116, 412), (116, 116), (412, 412)) + tri((160, 368), (160, 232), (296, 368)),
            ring(344, 168, 26, 44), rect(338, 104, 350, 232), rect(280, 162, 408, 174)],
    # decks: a slide with a chart on a stand
    "deck": [rect(100, 108, 412, 316) + rect(126, 134, 386, 290),
             rect(156, 236, 196, 270) + rect(216, 200, 256, 270) + rect(276, 168, 316, 270),
             rect(246, 316, 266, 420), bar(256, 330, 186, 420, 20), bar(256, 330, 326, 420, 20)],
    # documents: a page with a folded corner and text
    "docs": [poly([(144, 96), (312, 96), (376, 160), (376, 416), (144, 416)])
             + poly([(312, 96), (312, 160), (376, 160)])
             + rect(180, 210, 340, 230) + rect(180, 254, 340, 274) + rect(180, 298, 340, 318) + rect(180, 342, 286, 362)],
    # PDF: a page outline with lines and a redaction bar
    "pdf": [poly([(144, 96), (312, 96), (376, 160), (376, 416), (144, 416)])
            + poly([(170, 122), (300, 122), (350, 172), (350, 390), (170, 390)]),
            rect(196, 196, 324, 214) + rect(196, 236, 324, 254) + rect(196, 316, 300, 334),
            rect(188, 270, 332, 302)],
    # spreadsheets: a table with a header row
    "grid": [rect(108, 128, 404, 384)
             + "".join(rect(124 + c * 94, 204 + r * 60, 204 + c * 94, 252 + r * 60) for r in range(3) for c in range(3))],
}

# (key, label, main, partner, grid rotation). Mains follow the old tiles where a tool had one.
TOOLS = [
    ("suite", "Freehold", "#1b1a2e", "#ff5a36", 0),
    ("vector", "Vector", "#ff4d2e", "#ffc21a", 0),
    ("photo", "Photo", "#2f6bff", "#ff5fa2", 90),
    ("film", "Film", "#7b3fff", "#00d9b5", 180),
    ("sound", "Sound", "#00a8c8", "#d8ff3a", 270),
    ("design", "Design", "#5fb31c", "#ff7a1a", 90),
    ("fig", "Fig", "#02c98a", "#ff4fd8", 180),
    ("ani", "Ani", "#e8c800", "#ff3d7f", 270),
    ("effect", "Effect", "#e0368f", "#ffd43b", 0),
    ("light", "Light", "#f29d16", "#3d5afe", 90),
    ("texture", "Texture", "#c2672b", "#58d0ff", 180),
    ("material", "Material", "#168a9c", "#ffb02e", 270),
    ("solid", "Solid", "#55657e", "#ffb000", 0),
    ("cad", "CAD", "#0f4c9a", "#ffd60a", 90),
    ("deck", "Deck", "#ff7a00", "#2ec4ff", 180),
    ("docs", "Docs", "#3b5bdb", "#ffd23f", 270),
    ("pdf", "PDF", "#c1122f", "#ffcf3f", 0),
    ("grid", "Grid", "#1f9d55", "#c8f03c", 90),
]


def P(fill, d):
    return f'<path fill="{fill}" fill-rule="evenodd" d="{d}"/>'


def icon(uid, key, c1, c2, rot, small=False):
    dark = mix(c1, "#000000", 0.35)
    cells = (P(c1, rect(0, 0, 256, 256)) + P(dark, "M0 256A256 256 0 0 1 256 0V256Z")
             + P(c2, rect(256, 0, 512, 256)) + P(c1, "M256 0A128 128 0 0 1 256 256Z")
             + P(INK, rect(0, 256, 256, 512)) + P(c2, tri((0, 512), (256, 512), (256, 256)))
             + P(dark, rect(256, 256, 512, 512)) + P(c1, circle(384, 384, 92)))
    disc, s = (196, 0.66) if small else (150, 0.50)
    t = f"translate({256 - 256 * s} {256 - 256 * s}) scale({s})"
    glyph = "".join(f'<path fill="{INK}" fill-rule="evenodd" transform="{t}" d="{d}"/>' for d in GLYPH[key])
    return (f'<defs><clipPath id="{uid}c"><path d="{TILE}"/></clipPath></defs>'
            f'<g clip-path="url(#{uid}c)"><g transform="rotate({rot} 256 256)">{cells}</g>'
            f'{P(PAPER, circle(256, 256, disc))}{glyph}</g>')


for key, _, c1, c2, rot in TOOLS:
    for small in (False, True):
        name = f"{key}-small.svg" if small else f"{key}.svg"
        with open(os.path.join(OUT, name), "w", encoding="utf-8") as f:
            f.write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">{icon("i", key, c1, c2, rot, small)}</svg>\n')

# --- board: 18 at 150 px in three rows of six, then every icon at 48, 32 and 16 px -------------
BIG, GAP, LEFT, TOP = 150, 36, 48, 140
font = 'font-family="Inter, Liberation Sans, sans-serif"'
W = LEFT * 2 + 6 * BIG + 5 * GAP
rows = 3
small_top = TOP + rows * (BIG + 64) + 20
H = small_top + 3 * 70 + 40
parts = [f'<rect width="{W}" height="{H}" fill="#f6f4ef"/>',
         f'<text x="{LEFT}" y="68" {font} font-size="32" font-weight="600" fill="{INK}">Freehold app icons: J, quadrant grid</text>',
         f'<text x="{LEFT}" y="104" {font} font-size="17" fill="#55524c">The suite mark and all 17 tools. Below: every icon at 48 px (full cut), and 32 and 16 px (small cut: bigger disc and glyph).</text>']
for i, (key, label, c1, c2, rot) in enumerate(TOOLS):
    r, c = divmod(i, 6)
    x, y = LEFT + c * (BIG + GAP), TOP + r * (BIG + 64)
    parts.append(f'<g transform="translate({x} {y}) scale({BIG / 512:.6f})">{icon(f"b{key}", key, c1, c2, rot)}</g>')
    parts.append(f'<text x="{x + BIG / 2}" y="{y + BIG + 26}" text-anchor="middle" {font} font-size="15" fill="#55524c">{label}</text>')
for j, (sz, small) in enumerate([(48, False), (32, True), (16, True)]):
    y = small_top + j * 70
    parts.append(f'<text x="{LEFT}" y="{y + sz / 2 + 6}" {font} font-size="14" fill="#55524c">{sz} px</text>')
    step = (W - LEFT * 2 - 60) / len(TOOLS)
    for i, (key, _, c1, c2, rot) in enumerate(TOOLS):
        x = LEFT + 60 + i * step
        parts.append(f'<g transform="translate({x:.1f} {y}) scale({sz / 512:.6f})">{icon(f"s{sz}{key}", key, c1, c2, rot, small)}</g>')
with open(os.path.join(HERE, "board4.svg"), "w", encoding="utf-8") as f:
    f.write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">' + "".join(parts) + "</svg>\n")
print("wrote", len(TOOLS), "icons and board4.svg", W, H)
