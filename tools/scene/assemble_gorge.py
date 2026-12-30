"""Puts a gorge model together from pieces that were modelled one by one, each whole on all sides.

python3 tools/scene/assemble_gorge.py PIECES OUT KEY   (needs numpy and Pillow)

`PIECES` holds `<piece>.glb` and `<piece>_rgba.png` as `import_gorge.py --part` writes them. The result is one game GLB, one texture
and the same `_PART` numbers as `rig_gorge.py` writes. A piece used several times is painted once.
"""
import copy
import json
import math
from pathlib import Path
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rig_gorge import load, save  # noqa: E402

SIDE = 1024


def piece(source, at, size, part=0, turn=(0, 0, 0), stretch=(1, 1, 1), mirror=False, share=1.0):
    """One copy of `source`. The middle of its box comes to `at` `(x, up, z)`, its longest side is `size`. It is turned about x,
    then z, then the upright (degrees). `stretch` works on it before the turn. `share` gives it more or less of the texture."""
    return dict(source=source, at=at, size=size, part=part, turn=turn, stretch=stretch, mirror=mirror, share=share)


def moves(pivot=(0, 0, 0), axis=(0, 0, 1), turn=0.0, shift=(0, 0, 0), begin=0.0, end=1.0, hop=0.0, **more):
    return dict(pivot=list(pivot), axis=list(axis), turn=turn, shift=list(shift), span=[begin, end], fade=0.0, hop=hop, **more)


def rotation(turn):
    x, y, z = (math.radians(a) for a in turn)
    rx = np.array([[1, 0, 0], [0, math.cos(x), -math.sin(x)], [0, math.sin(x), math.cos(x)]])
    ry = np.array([[math.cos(y), 0, math.sin(y)], [0, 1, 0], [-math.sin(y), 0, math.cos(y)]])
    rz = np.array([[math.cos(z), -math.sin(z), 0], [math.sin(z), math.cos(z), 0], [0, 0, 1]])
    return ry @ rz @ rx


def placed(raw, one):
    """Points, normals and triangles of a copy where it belongs."""
    pos, nor, faces = (np.array(raw[k]) for k in ("pos", "nor", "faces"))
    scale = np.array(one["stretch"], float) * ((-1, 1, 1) if one["mirror"] else (1, 1, 1))
    pos = (pos - (pos.min(axis=0) + pos.max(axis=0)) / 2) * scale
    pos *= one["size"] / np.ptp(pos, axis=0).max()
    r = rotation(one["turn"])
    pos = pos @ r.T
    pos += np.array(one["at"]) - (pos.min(axis=0) + pos.max(axis=0)) / 2
    nor = nor / scale @ r.T
    return pos, nor / np.maximum(np.linalg.norm(nor, axis=1), 1e-9)[:, None], faces[:, ::-1] if one["mirror"] else faces


def tiles(weights):
    """Squares for the pictures of the pieces: as large as fit, their areas as `weights` ask."""
    names = sorted(weights, key=lambda k: -weights[k])

    def lay(scale):
        out, shelves, y = {}, [], 0  # shelves: [top, height, used]
        for k in names:
            side = max(96, int(math.sqrt(weights[k]) * scale) // 16 * 16)
            home = next((s for s in shelves if s[1] >= side and s[2] + side <= SIDE), None)
            if not home:
                if y + side > SIDE or side > SIDE:
                    return None
                home = [y, side, 0]
                shelves.append(home)
                y += side
            out[k] = (home[2], home[0], side)
            home[2] += side
        return out
    low, high = 1.0, 1e5
    for _ in range(60):
        middle = (low + high) / 2
        low, high = (middle, high) if lay(middle) else (low, middle)
    return lay(low)


def dewdrop(rounds=22, rows=16):
    """A smooth drop, round below and drawn to a point above, with a soft light of its own. Returns it like a loaded piece."""
    a = np.linspace(0, math.pi, rows + 1)  # from the lowest point to the tip
    r, y = np.sin(a) * np.sin(a / 2 + math.pi / 2) ** 0.9 * 0.62, -np.cos(a) / 2
    r[[0, -1]] = 0
    turn = 2 * math.pi * np.arange(rounds + 1) / rounds
    pos = np.stack([np.outer(r, np.cos(turn)), np.repeat(y[:, None], rounds + 1, 1), np.outer(r, np.sin(turn))], axis=2)
    dr, dy = np.gradient(r), np.gradient(y)
    nor = np.stack([np.outer(dy, np.cos(turn)), np.repeat(-dr[:, None], rounds + 1, 1), np.outer(dy, np.sin(turn))], axis=2)
    nor[0], nor[-1] = (0, -1, 0), (0, 1, 0)
    uv = np.stack([np.repeat(np.linspace(0.02, 0.98, rounds + 1)[None], rows + 1, 0),
                   np.repeat(np.linspace(0.98, 0.02, rows + 1)[:, None], rounds + 1, 1)], axis=2)
    faces, n = [], rounds + 1
    for i in range(rows):
        for k in range(rounds):
            p, q = i * n + k, (i + 1) * n + k
            faces += ([(p, q, q + 1)] if i < rows - 1 else []) + ([(p, q + 1, p + 1)] if i else [])
    side = 256
    up = np.linspace(1, 0, side)[:, None, None]
    colour = np.array([88, 158, 186]) * (1 - up) + np.array([170, 216, 226]) * up
    around = np.abs(np.linspace(0, 1, side)[None, :, None] - 0.3)
    shine = np.exp(-(around / 0.05) ** 2 - ((up - 0.42) / 0.16) ** 2)
    colour = np.clip(np.broadcast_to(colour, (side, side, 3)) + shine * 70, 0, 255).astype(np.uint8)
    picture = Image.fromarray(np.dstack([colour, np.full((side, side), 255, np.uint8)]), "RGBA")
    nor /= np.maximum(np.linalg.norm(nor, axis=2), 1e-9)[:, :, None]
    return dict(pos=pos.reshape(-1, 3), nor=nor.reshape(-1, 3), uv=uv.reshape(-1, 2), faces=np.array(faces), picture=picture)


def assemble(folder, out, name, plan):
    """Writes `<name>.glb` and `<name>_rgba.png` and returns the rig in the unit space of the result."""
    import io
    folder, raws, spread = Path(folder), {}, {}
    for one in plan["pieces"]:
        source = one["source"]
        if source == "dewdrop":
            raws[source] = dewdrop()
        elif source not in raws:
            doc, _, pos, nor, uv, faces = load(folder / f"{source}.glb")
            raws[source] = dict(doc=doc, pos=pos.astype(float), nor=nor.astype(float), uv=uv.astype(float), faces=faces,
                                picture=Image.open(folder / f"{source}_rgba.png").convert("RGBA"))
        p, _, f = placed(raws[source], one)
        area = 0.5 * np.linalg.norm(np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]]), axis=1).sum()
        spread[source] = max(spread.get(source, 0), area * one["share"])
    spots = tiles(spread)
    sheet = Image.new("RGBA", (SIDE, SIDE), (0, 0, 0, 255))
    for source, (x, y, side) in spots.items():
        bands = [band.resize((side, side), Image.LANCZOS) for band in raws[source]["picture"].split()]
        sheet.paste(Image.merge("RGBA", bands), (x, y))
    points, normals, corners, faces, number, count = [], [], [], [], [], 0
    for one in plan["pieces"]:
        raw = raws[one["source"]]
        x, y, side = spots[one["source"]]
        p, n, f = placed(raw, one)
        points.append(p); normals.append(n); faces.append(f + count)
        corners.append((raw["uv"] * side + (x, y)) / SIDE)
        number.append(np.full(len(p), one["part"]))
        count += len(p)
    p, n, t, f, k = (np.concatenate(a) for a in (points, normals, corners, faces, number))
    low, high = p.min(axis=0), p.max(axis=0)
    scale = 1 / (high - low).max()
    base = np.array([(low[0] + high[0]) / 2, low[1], (low[2] + high[2]) / 2])
    p = (p - base) * scale
    doc = copy.deepcopy(raws[plan["pieces"][0]["source"]]["doc"])
    data = io.BytesIO()
    sheet.convert("RGB").save(data, "PNG", optimize=True)
    save(Path(out) / f"{name}.glb", doc, [data.getvalue()], p, n, t, f, k)
    sheet.save(Path(out) / f"{name}_rgba.png", optimize=True)
    rig = copy.deepcopy(plan["rig"])
    for part in rig.get("parts", []):
        part["pivot"] = ((np.array(part["pivot"]) - base) * scale).round(5).tolist()
        part["shift"] = (np.array(part["shift"]) * scale).round(5).tolist()
        part["hop"] = round(part["hop"] * scale, 5)
    if "soak" in rig:  # the drop that sinks into the bud
        soak = rig["soak"]
        soak["base"] = round((soak["base"] - base[1]) * scale, 5)
        soak["at"] = ((np.array(soak["at"]) - base) * scale).round(5).tolist()
        soak["sink"] = round(soak["sink"] * scale, 5)
        soak["over"] = [[round(r * scale, 5), round((y - base[1]) * scale, 5)] for r, y in soak["over"]]
    print("ASSEMBLED", name, len(f), "triangles", {s: v[2] for s, v in spots.items()}, "scale", round(scale, 4))
    return rig, len(f)


def cane_bundle():
    """Nine loose canes, eight round one, held by two halves of a rope. The halves fly off to the front and back, then four canes
    fall to each side like a fan, and the middle one falls between two of them."""
    pieces, parts, ring, thick = [], [], 0.308, 0.118
    for k, (angle, fall) in enumerate([(22.5, 20), (67.5, 48), (112.5, 132), (157.5, 160), (202.5, 200), (247.5, 228), (292.5, 312),
                                       (337.5, 340)]):
        a, f = math.radians(angle), math.radians(fall)
        x, z, dx, dz, tall = ring * math.cos(a), ring * math.sin(a), math.cos(f), math.sin(f), 1 - 0.025 * (k * 5 % 4)
        pieces.append(piece("89_cane", (x, tall / 2, z), tall, k + 1, turn=(0, 75 * k, 0), stretch=(0.84 / tall, 1, 0.84 / tall)))
        begin = 0.2 + 0.03 * (k * 3 % 8)
        parts.append(moves((x + dx * thick, 0, z + dz * thick), (dz, 0, -dx), 90, begin=begin, end=begin + 0.42))
    pieces.append(piece("89_cane", (0, 0.515, 0), 1.03, 9, turn=(0, 40, 0), stretch=(0.82, 1, 0.82)))
    parts.append(moves((thick, 0, 0), turn=-90, shift=(0.62, 0, 0), begin=0.52))
    for k, side in enumerate((1, -1)):
        pieces.append(piece("89_rope", (0, 0.497, side * 0.243), 1.07, 10 + k, turn=(0, 90 - 90 * side, 0), stretch=(1, 0.7, 1)))
        parts.append(moves((0, 0.497, side * 0.243), (0, 1, 0), 28, (0, -0.36, side * 0.95), end=0.42, hop=0.14))
    return dict(pieces=pieces, rig=dict(clip="once", seconds=1.1, parts=parts))


def bud():
    """Three petals inside and three outside round the heart of the flower, closed to a point, a dewdrop on top."""
    pieces, parts = [piece("106_base", (0, 0.08, 0), 0.92, turn=(0, 45, 0))], []
    for k in range(6):
        a, outer = math.radians(60 * k + 15), k % 2
        far, tall = (0.078, 0.47) if outer else (0.06, 0.475)
        x, z = math.sin(a), math.cos(a)
        pieces.append(piece("106_petal", (x * far, 0.32, z * far), tall, k + 2, turn=(72, 60 * k + 195, 0), stretch=(1.25, 0.85, 1)))
        parts.append(moves((x * 0.04, 0.12, z * 0.04), (z, 0, -x), 52 if outer else 34, begin=0.42 if outer else 0.5,
                           end=0.92 if outer else 1.0))
    drop = moves((0, 0.6, 0))
    pieces.append(piece("dewdrop", (0, 0.665, 0), 0.23, 1, stretch=(0.66, 1, 0.66)))
    soak = dict(part=1, base=0.552, end=0.42, at=[0, 0.552, 0], wide=1.6, sink=0.03, wet=[2, 3, 4, 5, 6, 7], tint=[0.52, 0.74, 0.84],
                over=[[0, 0.555], [0.05, 0.545], [0.09, 0.505], [0.14, 0.45], [0.19, 0.39], [0.24, 0.30]])
    return dict(pieces=pieces, rig=dict(clip="once", seconds=2.2, parts=[drop] + parts, soak=soak))


def chime(x, z, top, size, number, wide):
    return piece("88_big", (x, top - size / 2, z), size, number, turn=(0, 100 * number, 0), stretch=(wide, 1, wide))


def shrimp(joint=(0.205, 0.105, 0.5), size=0.25, yaw=38, roll=24, close=20, windup=1.7):
    """The body with a red claw on each front arm. The white finger turns on the upper horn of the claw."""
    pieces, parts = [piece("78_body", (0, 0.253, 0), 1.0)], []
    for number, side in ((1, 1), (2, -1)):
        a = math.radians(yaw)
        out = lambda x, y, z: (side * (joint[0] + size * (x * math.cos(a) + z * math.sin(a))), joint[1] + size * y,
                               joint[2] + size * (-x * math.sin(a) + z * math.cos(a)))  # from the claw's own space
        pieces.append(piece("78_claw", out(0, 0, 0), size, turn=(0, side * yaw, 0), mirror=side < 0))
        pieces.append(piece("78_thumb", out(-0.3, 0.13, 0), size * 0.56, number, turn=(0, side * yaw, side * roll),
                            stretch=(1, 0.9, 0.62), mirror=side < 0))
        parts.append(moves(out(-0.08, 0.2, 0), (side * math.sin(a), 0, math.cos(a)), side * close, windup=windup))
    return dict(pieces=pieces, rig=dict(clip="once", seconds=0.45, parts=parts))


def bamboo_clump():
    """Canes on their mound under a crown of leafy tufts. Every tuft turns its painted face outwards."""
    pieces = [piece("108_foot", (0, 0.25, 0), 0.5, stretch=(0.9, 1.2, 0.9), share=1.6), piece("108_tuft", (0, 0.46, 0.0), 0.27, turn=(0, 70, 0)),
              piece("108_tuft", (0, 0.66, 0.01), 0.3, turn=(0, -20, 0))]
    for count, far, up, size, tip, first in ((4, 0.165, 0.42, 0.25, -6, 20), (5, 0.195, 0.58, 0.3, 8, 50), (4, 0.135, 0.75, 0.28, 26, 10)):
        for k in range(count):
            yaw = first + 360 * k / count + 9 * (-1) ** k
            a, wave = math.radians(yaw), 0.024 * (-1) ** (k + count)
            pieces.append(piece("108_tuft", (far * math.sin(a), up + wave, far * math.cos(a)), size * (1 + 0.06 * (k % 3 - 1)),
                                turn=(-tip, yaw, 7 * (k % 3 - 1)), mirror=k % 2 == 1))
    pieces.append(piece("108_tuft", (0.01, 0.89, 0), 0.25, turn=(-35, 15, 0)))
    return dict(pieces=pieces, rig=dict(clip="flower", top=1.0, power=1.8, spread=3, angle=8))


SETS = {
    "108": ("108_emerald_bamboo_clump", bamboo_clump()),
    "73": ("73_giant_bamboo_boss_turtle", dict(
        pieces=[piece("73_body", (0, 0.211, 0), 1.0, stretch=(1, 0.8, 1)),
                piece("73_low_in", (0, 0.345, -0.06), 1.12, 3, turn=(-6, 0, 0), stretch=(0.9, 0.62, 1)),
                piece("73_mid_in", (0, 0.632, -0.07), 0.8, 2, turn=(-6, 0, 0), stretch=(0.94, 0.55, 1)),
                piece("73_top_in", (0, 0.888, -0.085), 0.36, 1, turn=(-4, 40, 0), stretch=(1, 0.75, 1))],
        rig=dict(clip="once", seconds=2.4, parts=[
            moves((0, 0.888, -0.085), turn=-130, shift=(0.72, -0.766, 0.1), end=0.36, hop=0.12),
            moves((0, 0.632, -0.07), turn=160, shift=(-0.98, -0.43, 0), begin=0.32, end=0.68, hop=0.2),
            moves((0, 0.345, -0.06), (1, 0, 0), -165, (0, -0.125, -1.08), begin=0.64, hop=0.26)]))),
    "78": ("78_torrent_snap_shrimp", shrimp()),
    "88": ("88_stalactite_chime_trio", dict(
        pieces=[piece("88_ledge", (0, 0.888, 0), 1.0, stretch=(1, 0.7, 1)), chime(-0.265, 0.01, 0.835, 0.48, 1, 1.2),
                chime(0, 0.02, 0.86, 0.86, 2, 0.9), chime(0.265, 0, 0.83, 0.45, 3, 1.2)],
        rig=dict(clip="swing", seconds=1.6, strike=17, parts=[
            moves((x, y, z), (0.9, 0, 0.436), 1) for x, y, z in ((-0.265, 0.79, 0.01), (0, 0.78, 0.02), (0.265, 0.785, 0))]))),
    "90": ("90_water_diverter_turntable", dict(
        pieces=[piece("90_ring", (0, 0.111, 0), 1.0), piece("90_disc", (0, 0.1355, 0), 0.722, 1),
                piece("90_lever", (0.165, 0.266, 0.354), 0.5, 1, turn=(0, -65, 0))],
        rig=dict(clip="step", seconds=0.45, parts=[moves(axis=(0, 1, 0), turn=90)]))),
    "91": ("91_two_stage_water_lock", dict(
        pieces=[piece("91_base", (0, 0.263, 0), 1.0), piece("91_gate", (-0.005, 0.268, 0.23), 0.508, 1),
                piece("91_gate", (-0.005, 0.465, -0.3), 0.508, 2)],
        rig=dict(clip="once", seconds=3.2, parts=[moves(shift=(0, 0.2, 0), end=0.5), moves(shift=(0, 0.2, 0), begin=0.5)]))),
    "106": ("106_dewdrop_blossom_bud", bud()),
    "102": ("102_wind_rotor_wicker_basket", dict(
        pieces=[piece("102_basket", (0, 0.43, 0), 0.86), piece("102_rotor", (0.0382, 0.904, 0.0082), 0.85, 1)],
        rig=dict(clip="spin", seconds=1.4, parts=[moves((0.023, 0.904, 0.002), (0, 1, 0), 360)]))),
    "89": ("89_brittle_bamboo_bundle", cane_bundle()),
    "103": ("103_stone_counterweight_scale", dict(
        pieces=[piece("103_rock", (0, 0.13, 0), 0.30), piece("103_beam", (0, 0.315, 0), 1.0, 1)],
        rig=dict(clip="seesaw", seconds=0.6, parts=[moves(pivot=(0, 0.245, 0), turn=-14)]))),
    "100": ("100_shale_wind_sluice_gate", dict(
        pieces=[piece("100_pillar", (-0.362, 0.415, 0), 0.83), piece("100_pillar", (0.362, 0.415, 0), 0.83, turn=(0, 180, 0)),
                piece("100_slab", (0, 0.53, 0), 1.06, 1, stretch=(0.72, 1, 1))],
        rig=dict(clip="once", seconds=0.9, parts=[moves(shift=(0, 0.6, 0))]))),
    "107": ("107_stacked_cairn_marker", dict(
        pieces=[piece("107_1", (0, 0.1745, 0), 0.55, stretch=(1, 1.25, 1)), piece("107_2", (0.008, 0.4634, 0), 0.483, 1),
                piece("107_3", (-0.001, 0.6637, 0), 0.397, 2), piece("107_4", (0.028, 0.8039, 0), 0.25, 3),
                piece("107_5", (0.017, 0.9167, 0), 0.164, 4)],
        rig=dict(clip="once", seconds=1.2, parts=[
            moves(pivot=(0.008, 0.4634, 0), axis=(1, 0, 0), turn=150, shift=(0.1, -0.302, 0.64), begin=0.42, hop=0.15),
            moves(pivot=(-0.001, 0.6637, 0), turn=175, shift=(-0.64, -0.581, 0.1), begin=0.12, end=0.74, hop=0.14),
            moves(pivot=(0.028, 0.8039, 0), turn=-230, shift=(0.72, -0.689, -0.16), begin=0.04, end=0.62, hop=0.12),
            moves(pivot=(0.017, 0.9167, 0), turn=-300, shift=(0.98, -0.8415, 0.12), end=0.6, hop=0.08)]))),
}

if __name__ == "__main__":
    pieces, target, key = sys.argv[1:]
    slug, plan = SETS[key]
    print(json.dumps(assemble(pieces, target, slug, plan)[0]))
