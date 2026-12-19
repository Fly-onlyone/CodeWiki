"""Writes the step files of the CodeLore icon next to this script.

Takes no arguments; build-all.ps1 runs it. Each step file is a PhotoCraft command script (a JSON list of {cmd, params}) that
build-icon.ps1 plays to draw a 1024 px master:

  candidate-a3i-ocean.json        the full art (frames of 40 px and up): ocean-blue tile, glow, faint starfield, constellation
                                  and a detailed open book with a ribbon
  candidate-a3g-small-ocean.json  the small art (frames of 16 to 32 px): the same tile and colors with three big stars and a
                                  plainer book, so that it still reads at 16 px
"""
import json, pathlib, random

HERE = pathlib.Path(__file__).parent


def save(name, cmds):
    (HERE / f"candidate-{name}.json").write_text(json.dumps(cmds, indent=1))


def knot(a, i=None, o=None):
    return {"anchor": list(a), "in": list(i or a), "out": list(o or a), "smooth": False}


def path_cmd(name, knots, closed=True, fill=None, stroke=None, extra=None):
    p = {"kind": "path", "name": name, "fill": fill,
         "path": {"subpaths": [{"closed": closed, "op": "combine", "knots": knots}] + (extra or []), "fillRule": "nonzero"}}
    if stroke:
        p["stroke"] = stroke
    return {"cmd": "shape.create", "params": p}


def line_stroke(w, color, opacity=100):
    return {"width": w, "color": color, "opacity": opacity, "align": "center", "cap": "round", "join": "round"}


def grad(c0, c1, angle=0):
    return {"gradient": {"stops": [[0, c0], [1, c1]], "angle": angle, "style": "linear"}}


def tile(c0, c1):
    return {"cmd": "shape.create", "params": {"kind": "roundedRect", "rect": [64, 64, 896, 896], "radii": 197,
            "name": "Tile", "fill": {"gradient": {"stops": [[0, c0], [1, c1]], "angle": 270, "style": "linear"}}}}


def star(cx, cy, r, color, name):
    return {"cmd": "shape.create", "params": {"kind": "star", "name": name, "rect": [cx - r, cy - r, 2 * r, 2 * r],
            "sides": 4, "starRatio": 0.38, "fill": color}}


def glow_cmd(color, rect=(232, 110, 560, 560), alpha=1.0):
    r, g, b = (int(color[i:i + 2], 16) / 255 for i in (1, 3, 5))
    return {"cmd": "shape.create", "params": {"kind": "ellipse", "name": "Glow", "rect": list(rect),
            "fill": {"gradient": {"stops": [[0, [r, g, b, alpha]], [1, [r, g, b, 0.0]]], "angle": 0, "style": "radial"}}}}


def constellation(pts, order, line, star_c, r_main=60, r=50, width=20, opacity=90):
    out = [path_cmd("Constellation", [knot(pts[k]) for k in order], closed=False, stroke=line_stroke(width, line, opacity))]
    out += [star(p[0], p[1], r_main if i == 0 else r, star_c, "Star-" + k) for i, (k, p) in enumerate(pts.items())]
    return out


def book_detail():
    """An open book: cover, three stacked page edges on each side, curved shaded pages, spine, text lines and a ribbon."""
    out = [path_cmd("Cover", [knot(p) for p in [(120, 730), (512, 840), (904, 730), (904, 800), (512, 910), (120, 800)]], fill="#E0A93B"),
           path_cmd("CoverRim", [knot(p) for p in [(120, 733), (512, 843), (904, 733)]], closed=False, stroke=line_stroke(7, "#F8D98A", 85))]
    for side in (-1, 1):
        for n, d in enumerate((10, 19, 28)):
            col = "#F0C860" if n == 2 else ("#CBBA8E" if n % 2 == 0 else "#B8A676")
            xs = [(150, 770 + d), (500, 830 + d)] if side < 0 else [(874, 770 + d), (524, 830 + d)]
            out.append(path_cmd("Edge", [knot(p) for p in xs], closed=False, stroke=line_stroke(6, col, 95)))
    out.append(path_cmd("PageL", [knot((500, 615), i=(500, 615), o=(500, 615)), knot((150, 568), i=(330, 548)), knot((150, 770)), knot((500, 830))],
                        fill=grad("#FFF8E4", "#D6C79C", 0)))
    out.append(path_cmd("PageR", [knot((524, 615)), knot((874, 568), i=(694, 548)), knot((874, 770)), knot((524, 830))],
                        fill=grad("#D6C79C", "#FFF8E4", 0)))
    out.append(path_cmd("Spine", [knot((512, 618)), knot((512, 840))], closed=False, stroke=line_stroke(9, "#6E4F1E", 80)))
    for side in (-1, 1):
        for k, ln in enumerate((240, 240, 240, 150)):
            y = 612 + k * 40
            if side < 0:
                a, b = (205, y), (205 + ln, y + 0.157 * ln)
            else:
                a, b = (1024 - 205, y), (1024 - 205 - ln, y + 0.157 * ln)
            out.append(path_cmd("Text", [knot(a), knot(b)], closed=False, stroke=line_stroke(9, "#BBA878", 80)))
    out.append(path_cmd("Ribbon", [knot(p) for p in [(496, 826), (528, 826), (528, 930), (512, 908), (496, 930)]], fill="#B3262E"))
    return out


# Ocean: the tile's two colors and the glow.
TILE_TOP, TILE_BOTTOM, GLOW = "#1F6FB2", "#0A2550", "#6EC8FF"
GOLD = "#FFE08A"

# The five stars of the constellation, drawn in this order along the line s3, s2, s1, s4, s5.
p3 = {"s1": (512, 470), "s2": (340, 360), "s3": (430, 210), "s4": (660, 300), "s5": (700, 160)}

# A faint starfield behind the art, seeded so that every run draws the same sky.
rnd = random.Random(7)
field = []
for i in range(26):
    x, y = rnd.randint(150, 880), rnd.randint(130, 560)
    if (x - 512) ** 2 + (y - 512) ** 2 < 410 ** 2 and not any(abs(x - p[0]) < 90 and abs(y - p[1]) < 90 for p in p3.values()):
        field.append(star(x, y, rnd.choice((10, 13, 16)), [0.9, 0.93, 1.0, 0.55], f"Dust{i}"))

save("a3i-ocean", [tile(TILE_TOP, TILE_BOTTOM), glow_cmd(GLOW, alpha=0.85)] + field
     + constellation(p3, ("s3", "s2", "s1", "s4", "s5"), GOLD, GOLD) + book_detail())

# The small art: no glow and no starfield, three big stars on a thick plain line, and a plainer book kept inside the tile.
sp = {"s1": (235, 415, 120), "s2": (512, 245, 135), "s3": (789, 415, 120)}
save("a3g-small-ocean", [tile(TILE_TOP, TILE_BOTTOM), path_cmd("Constellation", [knot(p[:2]) for p in sp.values()], closed=False, stroke=line_stroke(36, GOLD, 65))]
     + [path_cmd("Cover", [knot(p) for p in [(130, 730), (512, 850), (894, 730), (894, 830), (512, 940), (130, 830)]], fill="#E0A93B"),
        path_cmd("PageL", [knot(p) for p in [(486, 620), (150, 560), (150, 790), (486, 860)]], fill="#F6ECD2"),
        path_cmd("PageR", [knot(p) for p in [(538, 620), (874, 560), (874, 790), (538, 860)]], fill="#F6ECD2")]
     + [star(x, y, r, GOLD, "Star-" + k) for k, (x, y, r) in sp.items()])
