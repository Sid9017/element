"""Copies the pictures and props the game reads at run time into an assembled app folder:

    python3 scripts/assets.py APP

The Store takes 100 MiB for the packages of all systems together (the last job of CI adds them up), so they travel light:
Blender packs a picture into every GLB that the game never looks at, which is left out, and the colours of the
props go along at half their size and with 64 shades of each. A handheld has no memory for more either.
"""

from concurrent.futures import ProcessPoolExecutor
from itertools import accumulate
import json
from pathlib import Path
import shutil
import struct
import sys
import zlib

SOURCE = Path("assets")
WHOLE = ["textures/*.png", "ui/*.png"]
SHAPES = "scene/props/*.glb"
COLOURS = "scene/props/*_rgba.png"


def bare(glb: bytes) -> bytes:
    """The same GLB without its pictures."""
    kind, version, _, size, _ = struct.unpack_from("<4sIIII", glb)
    assert kind == b"glTF" and version == 2
    about = json.loads(glb[20 : 20 + size])
    numbers = glb[20 + size + 8 :]
    pictures = {image["bufferView"] for image in about.pop("images", [])}
    for unused in ("textures", "samplers", "materials", "extensionsUsed"):
        about.pop(unused, None)
    for mesh in about["meshes"]:
        for part in mesh["primitives"]:
            part.pop("material", None)
    views = about["bufferViews"]
    kept = [view for k, view in enumerate(views) if k not in pictures]
    assert views[: len(kept)] == kept, "a picture lies between the numbers of the mesh"
    about["bufferViews"] = kept
    end = max(view.get("byteOffset", 0) + view["byteLength"] for view in kept)
    end += -end % 4
    about["buffers"][0]["byteLength"] = end
    text = json.dumps(about, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    chunks = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", end, b"BIN\0") + numbers[:end]
    return struct.pack("<4sII", b"glTF", 2, 12 + len(chunks)) + chunks


def read_png(data: bytes) -> tuple[int, list[bytes]]:
    """Width and rows of a PNG with 8 bits each for red, green, blue and alpha."""
    at, packed = 8, b""
    while at < len(data):
        size, kind = struct.unpack_from(">I4s", data, at)
        body = data[at + 8 : at + 8 + size]
        if kind == b"IHDR":
            width, height, depth, colours, _, _, woven = struct.unpack(">IIBBBBB", body)
            assert (depth, colours, woven) == (8, 6, 0), "not a plain RGBA picture"
        elif kind == b"IDAT":
            packed += body
        at += 12 + size
    raw, wide = zlib.decompress(packed), width * 4
    rows, above = [], bytes(wide)
    for y in range(height):
        first = y * (wide + 1)
        how, line = raw[first], bytearray(raw[first + 1 : first + 1 + wide])
        if how == 1:
            for c in range(4):
                line[c::4] = bytes(accumulate(line[c::4], lambda a, b: a + b & 255))
        elif how == 2:
            line = bytes(a + b & 255 for a, b in zip(line, above))
        elif how == 3:
            for k in range(wide):
                left = line[k - 4] if k > 3 else 0
                line[k] = line[k] + (left + above[k] >> 1) & 255
        elif how == 4:
            for k in range(wide):
                left, corner = (line[k - 4], above[k - 4]) if k > 3 else (0, 0)
                up = above[k]
                a, b, c = abs(up - corner), abs(left - corner), abs(left + up - 2 * corner)
                line[k] = line[k] + (left if a <= b and a <= c else up if b <= c else corner) & 255
        above = bytes(line)
        rows.append(above)
    return width, rows


def halved(rows: list[bytes]) -> list[bytes]:
    """Every four texels become their mean. Empty ones, all zero, between the painted islands do not count."""
    small = []
    for one, two in zip(rows[::2], rows[1::2]):
        line = bytearray(len(one) // 2)
        quads = [[one[c::8], one[c + 4 :: 8], two[c::8], two[c + 4 :: 8]] for c in range(4)]
        painted = [[any(texel) for texel in zip(*(quads[c][k] for c in range(4)))] for k in range(4)]
        count = [sum(quad) for quad in zip(*painted)]
        for c in range(4):
            line[c::4] = bytes((sum(quad) + n // 2) // n if n else 0 for n, quad in zip(count, zip(*quads[c])))
        small.append(bytes(line))
    return small


def write_png(width: int, rows: list[bytes]) -> bytes:
    raw = b"".join(b"\1" + bytes(a - b & 255 for a, b in zip(row, bytes(4) + row)) for row in rows)
    head = struct.pack(">IIBBBBB", width, len(rows), 8, 6, 0, 0, 0)
    chunks = [(b"IHDR", head), (b"IDAT", zlib.compress(raw, 9)), (b"IEND", b"")]
    packed = (struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body)) for kind, body in chunks)
    return b"\x89PNG\r\n\x1a\n" + b"".join(packed)


def lighten(source: Path, target: Path) -> None:
    width, rows = read_png(source.read_bytes())
    shades = bytes(min(round(v / 4) * 4, 255) for v in range(256))
    target.write_bytes(write_png(width // 2, [row.translate(shades) for row in halved(rows)]))


def main() -> None:
    app = Path(sys.argv[1]) / "assets"

    def place(source: Path) -> Path:
        path = app / source.relative_to(SOURCE)
        path.parent.mkdir(parents=True, exist_ok=True)
        return path

    for source in (path for pattern in WHOLE for path in sorted(SOURCE.glob(pattern))):
        shutil.copyfile(source, place(source))
    for source in sorted(SOURCE.glob(SHAPES)):
        place(source).write_bytes(bare(source.read_bytes()))
    colours = sorted(SOURCE.glob(COLOURS))
    with ProcessPoolExecutor() as pool:
        list(pool.map(lighten, colours, map(place, colours)))
    files = [path for path in app.rglob("*") if path.is_file()]
    print(f"{len(files)} files, {sum(path.stat().st_size for path in files) / 1e6:.1f} MB, in {app}")


if __name__ == "__main__":
    main()
