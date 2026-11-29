"""Generate VectorCraft command scripts for the MokkaTerm logo.

Usage (from this directory):
    V=/path/to/vectorcraft-cli
    python3 generate.py icon > /tmp/icon.json && $V run --commands /tmp/icon.json \
        --export mokkaterm-icon.svg --export mokkaterm-icon.png --export mokkaterm-icon.vectorcraft
    python3 generate.py mark > /tmp/mark.json && $V run --commands /tmp/mark.json \
        --export mokkaterm-mark.svg --export mokkaterm-mark.png --export mokkaterm-mark.vectorcraft
    python3 generate.py lockup "Avenir Next" 1160 > /tmp/logo.json && $V run --commands /tmp/logo.json \
        --export mokkaterm-logo.svg --export mokkaterm-logo.vectorcraft
    $V run --commands /tmp/logo.json --scale 2 --export mokkaterm-logo.png
"""
import json
import sys

ESPRESSO = "#2B1A12"
FACET = "#4A2F22"
CREMA = "#E39B45"
WHITE = "#FFFFFF"

# Mark geometry in design space (y down). Bounds ~ x 290..770, y 110..820.
MARK_BOUNDS = (312, 110, 770, 820)


class Doc:
    def __init__(self, width, height, s=1.0, tx=0.0, ty=0.0, name="MokkaTerm"):
        self.cmds = [{"command": "file.new", "params": {"name": name, "width": width, "height": height, "units": "Pixels"}}]
        self.s, self.tx, self.ty = s, tx, ty

    def p(self, x, y):
        return round(x * self.s + self.tx, 3), round(y * self.s + self.ty, 3)

    def add(self, command, **params):
        self.cmds.append({"command": command, "params": params})
        return len(self.cmds) - 1

    def ref(self, i):
        return f"${i}.id"

    def fill(self, i, color, name):
        self.add("paint.setFill", ids=[self.ref(i)], color=color)
        self.add("paint.setStroke", ids=[self.ref(i)], none=True)
        self.add("object.setProps", ids=[self.ref(i)], name=name)

    def poly(self, pts, color, name):
        i = self.add("path.create", anchors=[dict(zip("xy", self.p(*q))) for q in pts], closed=True)
        self.fill(i, color, name)
        return i

    def rrect(self, x, y, w, h, r, color, name):
        X, Y = self.p(x, y)
        i = self.add("shape.rectangle", x=X, y=Y, width=w * self.s, height=h * self.s, radius=r * self.s)
        self.fill(i, color, name)
        return i

    def stroke_path(self, d_pts, width, color, name, closed=False):
        """d_pts: list of ('M'|'L'|'C', coords...) in design space."""
        parts = []
        for seg in d_pts:
            op, *nums = seg
            coords = []
            for k in range(0, len(nums), 2):
                coords.extend(self.p(nums[k], nums[k + 1]))
            parts.append(op + " ".join(f"{c:g}" for c in coords))
        i = self.add("path.create", d=" ".join(parts), closed=closed)
        self.add("paint.setFill", ids=[self.ref(i)], none=True)
        self.add("paint.setStroke", ids=[self.ref(i)], color=color)
        self.add("stroke.set", ids=[self.ref(i)], weight=width * self.s, cap="round", join="round")
        self.add("object.setProps", ids=[self.ref(i)], name=name)
        return i

    def mark(self):
        # Steam: two aroma wisps rising from the lid.
        self.stroke_path([("M", 478, 212), ("C", 446, 182, 510, 152, 478, 118)], 28, CREMA, "Aroma sinistro")
        self.stroke_path([("M", 550, 204), ("C", 518, 176, 582, 150, 550, 126)], 28, CREMA, "Aroma destro")
        # Handle behind the body.
        self.stroke_path([("M", 652, 346), ("L", 752, 358), ("L", 728, 500), ("L", 634, 488)], 36, ESPRESSO, "Manico")
        # Knob and lid.
        self.rrect(486, 232, 52, 44, 12, ESPRESSO, "Pomello")
        self.poly([(366, 300), (658, 300), (626, 266), (398, 266)], ESPRESSO, "Coperchio")
        # Upper chamber with spout, and its light facet.
        self.poly([(352, 314), (312, 300), (360, 346), (392, 522), (632, 522), (672, 314)], ESPRESSO, "Raccoglitore")
        self.poly([(604, 314), (672, 314), (632, 522), (580, 522)], FACET, "Faccetta")
        # Waist.
        self.rrect(398, 534, 228, 22, 4, ESPRESSO, "Giunto")
        # Boiler with a ">" prompt cut out and a crema cursor.
        boiler = self.poly([(396, 568), (628, 568), (684, 820), (340, 820)], ESPRESSO, "Caldaia")
        chev = self.stroke_path([("M", 436, 640), ("L", 494, 690), ("L", 436, 740)], 36, ESPRESSO, "Prompt")
        self.add("select.set", ids=[self.ref(chev)])
        outline = self.add("object.path.outlineStroke")
        self.add("select.set", ids=[self.ref(boiler)])
        self.add("select.add", ids=[f"${outline}.ids.0"])
        cut = self.add("object.pathfinder.minusFront")
        self.add("select.none")
        self.poly([(588, 568), (628, 568), (684, 820), (642, 820)], FACET, "Faccetta caldaia")
        self.rrect(522, 712, 74, 34, 6, CREMA, "Cursore")
        return cut


def mark_doc():
    x0, y0, x1, y1 = MARK_BOUNDS
    d = Doc(1024, 1024, 1.0, 512 - (x0 + x1) / 2, 512 - (y0 + y1) / 2, "MokkaTerm mark")
    d.mark()
    return d


def icon_doc():
    # macOS icon grid: 824 px tile at 100 px, radius ~185.
    x0, y0, x1, y1 = MARK_BOUNDS
    s = 560 / (y1 - y0)
    d = Doc(1024, 1024, name="MokkaTerm icon")
    d.rrect(100, 100, 824, 824, 185, WHITE, "Sfondo")
    d.s, d.tx, d.ty = s, 512 - s * (x0 + x1) / 2, 512 - s * (y0 + y1) / 2
    d.mark()
    return d


def lockup_doc(font, width=1400):
    x0, y0, x1, y1 = MARK_BOUNDS
    s = 300 / (y1 - y0)
    d = Doc(width, 400, s, 60 - s * x0, 200 - s * (y0 + y1) / 2, "MokkaTerm logo")
    d.mark()
    d.s, d.tx, d.ty = 1, 0, 0
    t = d.add("text.create", x=300, y=252, text="mokkaterm", size=150, font=font, style="Demi Bold", color=ESPRESSO)
    d.add("text.setRangeStyle", id=d.ref(t), start=5, end=9, fill=CREMA)
    d.add("object.setProps", ids=[d.ref(t)], name="Wordmark")
    d.add("select.set", ids=[d.ref(t)])
    d.add("type.createOutlines")
    d.add("select.none")
    return d


if __name__ == "__main__":
    which = sys.argv[1]
    doc = {"mark": mark_doc, "icon": icon_doc}.get(which)
    doc = doc() if doc else lockup_doc(sys.argv[2], int(sys.argv[3]))
    json.dump(doc.cmds, sys.stdout, indent=1)
