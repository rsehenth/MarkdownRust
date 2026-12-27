"""Draw the icons of the program from the Sculta sources in assets/brand.

    python tools/icons.py <sculta.mjs>

Needs Pillow and Sculta 0.5.1 (npm sculta-3d). Writes assets/icon.ico,
assets/document.ico and the SVG and PNG files beside the sources.
"""
import io, re, struct, subprocess, sys, tempfile
from pathlib import Path
from PIL import Image, ImageDraw

BRAND = Path(__file__).resolve().parent.parent / "assets" / "brand"
SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]


def shapes(name, sculta, tmp):
    """The top face of every part, lowest first: (color, points)."""
    source = (BRAND / f"{name}.sculta").read_text("utf-8")
    colors = {n: tuple(round(float(v) * 255) for v in c.split(","))
              for n, c in re.findall(r"^(\w+) = .*color=\(([^)]*)\)", source, re.M)}
    obj = Path(tmp) / f"{name}.obj"
    subprocess.run(["node", sculta, "eval", "--strict", "--scene", "--out", str(obj)],
                   input=source, text=True, check=True, stdout=subprocess.DEVNULL)
    points, faces, part = [], [], None
    for line in obj.read_text("utf-8").splitlines():
        kind, *rest = line.split() or [""]
        if kind == "v":
            points.append(tuple(map(float, rest[:3])))
        elif kind == "o":
            part = rest[0]
        elif kind == "f":
            face = [points[int(v.split("/")[0]) - 1] for v in rest]
            heights = {round(p[2], 3) for p in face}
            if len(heights) == 1:
                faces.append((heights.pop(), part, face))
    top = {part: max(z for z, p, _ in faces if p == part) for part in colors}
    faces = sorted((f for f in faces if f[0] == top[f[1]]), key=lambda f: f[0])
    assert {f[1] for f in faces} == set(colors), "a part has no top face"
    return [(colors[p], [(x + 128, 128 - y) for x, y, _ in face]) for _, p, face in faces]


def raster(faces, size, over=16):
    image = Image.new("RGBA", (size * over,) * 2)
    draw, k = ImageDraw.Draw(image), size * over / 256
    for color, face in faces:
        draw.polygon([(x * k, y * k) for x, y in face], fill=color)
    return image.convert("RGBa").resize((size, size), Image.BOX).convert("RGBA")


def svg(faces):
    paths = "".join('<path fill="#%02x%02x%02x" d="M%sz"/>' % (*color, "L".join(f"{x:g} {y:g}" for x, y in face))
                    for color, face in faces)
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">{paths}</svg>\n'


def ico(images):
    """Bitmaps up to 128 pixels, for every reader of icons; PNG for 256."""
    head, body = struct.pack("<3H", 0, 1, len(images)), b""
    for image in images:
        out = io.BytesIO()
        image.save(out, "ICO", sizes=[image.size], bitmap_format="png" if image.width == 256 else "bmp")
        entry, data = out.getvalue()[6:18], out.getvalue()[22:]
        head += entry + struct.pack("<I", 6 + 16 * len(images) + len(body))
        body += data
    return head + body


def main(sculta):
    with tempfile.TemporaryDirectory() as tmp:
        for name, icon, limit in (("logo", "icon", 24), ("document", "document", 32)):
            full, small = shapes(name, sculta, tmp), shapes(f"{name}-small", sculta, tmp)
            images = [raster(small if s <= limit else full, s) for s in SIZES]
            (BRAND.parent / f"{icon}.ico").write_bytes(ico(images))
            (BRAND / f"{name}.svg").write_text(svg(full), "utf-8", newline="\n")
            images[-1].save(BRAND / f"{name}.png")
            with Image.open(BRAND.parent / f"{icon}.ico") as made:
                assert made.info["sizes"] == {(s, s) for s in SIZES}


main(sys.argv[1])
