"""How the gorge models move, and for a few of them where a piece is cut free inside its one game GLB.

blender -b --python-exit-code 1 -P tools/scene/rig_gorge.py -- assets/scene/props/92_hydraulic_pillar_platform.glb

Every vertex gets a number `_PART`: 0 stays, 1.. move. Models whose pieces come apart for all to see are not cut: each piece is a
model of its own, put together by `assemble_gorge.py`. A cut is only good enough where its faces stay out of sight.
`RIGS` is in the model's own unit space (longest side 1, base in the middle of the ground). `catalog.json` carries it as `rig`.
"""
import io
import json
import math
from pathlib import Path
import struct
import sys

import numpy as np


def box(low, high):
    """A block between two corners `(x, up, z)`."""
    return dict(kind="box", low=low, high=high)


def lathe(*profile, centre=(0, 0), rounds=32):
    """A solid turned about the upright through `centre` `(x, z)`, its outline given as `(radius, up)`."""
    return dict(kind="lathe", profile=profile, centre=centre, rounds=rounds)


def slab(corners, low=-1, high=1):
    """A block with the side view `(x, up)`, reaching across from `low` to `high`."""
    return dict(kind="slab", corners=corners, low=low, high=high)


def arc(x, up, radius, count=14):
    """The upper half of a log seen from its end, left to right."""
    return [(x - radius * math.cos(math.pi * k / count), up + radius * math.sin(math.pi * k / count)) for k in range(count + 1)]


def part(cut, pivot=(0, 0, 0), axis=(0, 0, 1), turn=0.0, shift=(0, 0, 0), begin=0.0, end=1.0, fade=0.0, hop=0.0):
    """The piece inside the solids of `cut`. It turns `turn` degrees about `axis` through `pivot`, moves by `shift`, `hop` high on
    the way, and shrinks by `fade` while the motion runs from `begin` to `end` of its time."""
    return dict(cut=cut, pivot=pivot, axis=axis, turn=turn, shift=shift, span=(begin, end), fade=fade, hop=hop)


# clip: how it is played. `swing`, `spin` and `life` run on their own, `once` runs there and back, `step` adds one more turn each
# time, `press` follows a load and rings out. `leaf`, `fern` and `bell` are the poses of `gorge_motion.rs`. `shape` names a bend of
# the whole mesh, for pieces that must stay one skin.
RIGS = {
    "68": dict(clip="life", shape="mother", low=0.86),
    "69": dict(clip="life", shape="baby", **{"from": 0.62}),
    "71": dict(clip="bell", hung="71_altar_bell", at=[[-0.196, 0.345, -0.076], [0.191, 0.345, -0.085]], scale=[0.125, 0.125],
               yaw=[32, -30], length=[0.75, 0.75]),
    "75": dict(clip="life", shape="arms", sway=0.05, **{"from": 0.38}),
    "76": dict(clip="life", shape="arms", sway=0.05, **{"from": 0.45}),
    "77": dict(clip="life", shape="fluff", centre=[0, 0.42, 0.01], inner=0.335, outer=0.43, sway=0.036, bob=0.012, foot=[0.06, 0.15],
               cap=[0.77, 0.83]),
    "84": dict(clip="leaf", metres=4.6, sag=1.05, stop=1.26, crown=0.3),
    "85": dict(clip="leaf", metres=5.4, sag=1.45, stop=1.74, crown=0.6),
    "86": dict(clip="shape", shape="curl", seconds=0.9, angle=-56, cup=[0.2, 0.27, -0.2],
               spine=[[-0.33, 0.17], [-0.31, 0.1], [-0.25, 0.05], [-0.18, 0.04], [-0.11, 0.06], [-0.06, 0.11], [-0.045, 0.18], [-0.04, 0.27]]),
    "87": dict(clip="hang", seconds=1.5, strike=24, pivot=[-0.08, 0.79, 0], axis=[1, 0, 0], bend=[0.8, 0.72]),
    "92": dict(clip="once", seconds=1.5, parts=[
        part([lathe((0, 0.165), (0.145, 0.165), (0.145, 0.7), (0.6, 0.7), (0.6, 1.2), (0, 1.2))], shift=(0, -0.55, 0))]),
    "93": dict(clip="once", seconds=0.95, parts=[
        part([slab([(-0.7, -0.1), (-0.362, -0.1)] + arc(-0.273, 0.082, 0.089) + [(-0.184, -0.1), (0.163, -0.1)]
                   + arc(0.258, 0.102, 0.095) + [(0.353, -0.1), (0.7, -0.1), (0.7, 1), (-0.7, 1)])], (-0.273, 0.082, 0), turn=64)]),
    "96": dict(clip="fern", metres=7, seconds=1.4, dry=[1.8, 0.66, 1.25]),
    "97": dict(clip="press", shape="pad", seconds=0.085, ring=0.32, drop=0.11, radius=0.4, rim=0.3),
    "99": dict(clip="once", seconds=0.5, parts=[part([box((-1, 0.125, -1), (1, 2, 1))], axis=(0, 1, 0), turn=90)]),
    "101": dict(clip="bell", hung="101_hanging_chime", at=[[-0.33, 0.02, 0], [0, 0.02, 0], [0.31, 0.02, 0]],
                scale=[1.36, 1.23, 0.95], length=[3.6, 3.2, 2.5]),
    "104": dict(clip="press", shape="tip", seconds=0.085, ring=0.3, drop=0.12, side=1),
    "105": dict(clip="flower", top=0.95, power=1.0, spread=9, angle=16),
}

TYPES = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}


def load(path):
    raw = Path(path).read_bytes()
    size = struct.unpack_from("<I", raw, 12)[0]
    doc = json.loads(raw[20:20 + size])
    data = raw[28 + size:]
    prim = doc["meshes"][0]["primitives"][0]

    def column(index):
        acc = doc["accessors"][index]
        view = doc["bufferViews"][acc["bufferView"]]
        kind = {5126: "<f4", 5123: "<u2"}[acc["componentType"]]
        at = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        return np.frombuffer(data, kind, acc["count"] * TYPES[acc["type"]], at).reshape(-1, TYPES[acc["type"]])

    images = [bytes(data[(v := doc["bufferViews"][i["bufferView"]]).get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]])
              for i in doc["images"]]
    attrs = prim["attributes"]
    return doc, images, *(column(attrs[k]) for k in ("POSITION", "NORMAL", "TEXCOORD_0")), column(prim["indices"]).reshape(-1, 3)


def save(path, doc, images, pos, nor, uv, faces, parts):
    out, views, accessors = io.BytesIO(), [], []

    def view(data, **more):
        out.write(b"\0" * (-out.tell() % 4))
        views.append(dict(buffer=0, byteOffset=out.tell(), byteLength=len(data), **more))
        out.write(data)
        return len(views) - 1

    def column(array, kind, shape, target, **more):
        accessors.append(dict(bufferView=view(array.tobytes(), target=target), componentType=kind, count=len(array), type=shape, **more))
        return len(accessors) - 1

    pos = pos.astype("<f4")
    attributes = dict(
        POSITION=column(pos, 5126, "VEC3", 34962, min=pos.min(0).tolist(), max=pos.max(0).tolist()),
        NORMAL=column(nor.astype("<f4"), 5126, "VEC3", 34962), TEXCOORD_0=column(uv.astype("<f4"), 5126, "VEC2", 34962),
        _PART=column(parts.astype("<f4")[:, None], 5126, "SCALAR", 34962))
    assert len(pos) < 65536
    indices = column(faces.astype("<u2").reshape(-1, 1), 5123, "SCALAR", 34963)
    for image, data in zip(doc["images"], images):
        image["bufferView"] = view(data)
    doc["meshes"][0]["primitives"] = [dict(doc["meshes"][0]["primitives"][0], attributes=attributes, indices=indices)]
    out.write(b"\0" * (-out.tell() % 4))
    data = out.getvalue()
    doc.update(accessors=accessors, bufferViews=views, buffers=[dict(byteLength=len(data))])
    head = json.dumps(doc, separators=(",", ":")).encode()
    head += b" " * (-len(head) % 4)
    Path(path).write_bytes(struct.pack("<4sIII4s", b"glTF", 2, 28 + len(head) + len(data), len(head), b"JSON") + head
                           + struct.pack("<I4s", len(data), b"BIN\0") + data)


def solid(bpy, shape):
    """The Blender object of one cutter. Blender is Z up: `(x, up, z)` becomes `(x, -z, up)`."""
    if shape["kind"] == "lathe":
        rounds, outline = shape["rounds"], shape["profile"]
        cx, cz = shape["centre"]
        points = [(cx + r * math.cos(a), -cz + r * math.sin(a), y)
                  for a in (2 * math.pi * i / rounds for i in range(rounds)) for r, y in outline]
        n = len(outline)
        faces = [(i * n + k, (i + 1) % rounds * n + k, (i + 1) % rounds * n + (k + 1) % n, i * n + (k + 1) % n)
                 for i in range(rounds) for k in range(n)]
    elif shape["kind"] == "slab":
        ring, n = shape["corners"], len(shape["corners"])
        points = [(x, -z, y) for z in (shape["low"], shape["high"]) for x, y in ring]
        faces = [tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))] + [(i, i + n, (i + 1) % n + n, (i + 1) % n) for i in range(n)]
    else:
        (x0, y0, z0), (x1, y1, z1) = shape["low"], shape["high"]
        ring = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
        n = len(ring)
        points = [(x, -z, y) for y in (y0, y1) for x, z in ring]
        faces = [tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))] + [(i, i + n, (i + 1) % n + n, (i + 1) % n) for i in range(n)]
    mesh = bpy.data.meshes.new("cut")
    mesh.from_pydata(points, [], faces)
    obj = bpy.data.objects.new("cut", mesh)
    bpy.context.collection.objects.link(obj)
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)  # the poles of a lathe
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-7)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    return obj


def combine(bpy, obj, other, how):
    bpy.context.view_layer.objects.active = obj
    change = obj.modifiers.new("cut", "BOOLEAN")
    change.operation, change.solver, change.object, change.use_hole_tolerant = how, "EXACT", other, True
    bpy.ops.object.modifier_apply(modifier=change.name)


def drop_crumbs(mesh):
    """Removes loose bits smaller than a thousandth of the piece, which a cut along a rough surface can leave."""
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(mesh)
    left, islands = set(bm.verts), []
    while left:
        group = [left.pop()]
        for v in group:
            for edge in v.link_edges:
                there = edge.other_vert(v)
                if there in left:
                    left.remove(there)
                    group.append(there)
        islands.append((sum(f.calc_area() for f in {f for v in group for f in v.link_faces}), group))
    most = max(area for area, _ in islands)
    loose = [v for area, group in islands if area < most * 0.004 for v in group]
    bmesh.ops.delete(bm, geom=loose, context="VERTS")
    bm.to_mesh(mesh)
    bm.free()


def rig(path, key):
    import bpy
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    doc, images, pos, nor, uv, faces = load(path)
    parts = RIGS.get(key, {}).get("parts", [])
    if not parts:
        return len(faces), [len(pos)]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    turned = np.column_stack([pos[:, 0], -pos[:, 2], pos[:, 1]]).astype(float)
    normal = np.column_stack([nor[:, 0], -nor[:, 2], nor[:, 1]]).astype(float)
    _, first, weld = np.unique(np.round(turned, 6), axis=0, return_index=True, return_inverse=True)
    corners = weld.ravel()[faces]
    whole = [t for t in corners if len(set(t)) == 3]
    mesh = bpy.data.meshes.new("rest")
    mesh.from_pydata(turned[first].tolist(), [], [list(map(int, t)) for t in whole])
    rest = bpy.data.objects.new("rest", mesh)
    bpy.context.collection.objects.link(rest)
    surface = BVHTree.FromPolygons([Vector(p) for p in turned], [tuple(map(int, t)) for t in faces], epsilon=0.0)

    pieces = []
    for number, piece in enumerate(parts, 1):
        cutter = solid(bpy, piece["cut"][0])
        for more in piece["cut"][1:]:
            combine(bpy, cutter, solid(bpy, more), "UNION")
        mine = rest.copy()
        mine.data = rest.data.copy()
        bpy.context.collection.objects.link(mine)
        combine(bpy, mine, cutter, "INTERSECT")
        combine(bpy, rest, cutter, "DIFFERENCE")
        assert len(mine.data.polygons) > 8, (path, number, "nothing there")
        pieces.append(mine)
    for obj in [rest] + pieces:
        if len(obj.data.polygons):
            drop_crumbs(obj.data)

    def weights(tri, p):
        a, b, c = turned[faces[tri]]
        u, v, w = b - a, c - a, p - a
        uu, uv_, vv, wu, wv = u @ u, u @ v, v @ v, w @ u, w @ v
        det = max(uu * vv - uv_ * uv_, 1e-18)
        s, t = (vv * wu - uv_ * wv) / det, (uu * wv - uv_ * wu) / det
        return np.clip([1 - s - t, s, t], 0, 1)

    rows = []
    for number, obj in enumerate([rest] + pieces):
        mesh = obj.data
        mesh.calc_loop_triangles()
        for tri in mesh.loop_triangles:
            at = np.array([mesh.vertices[i].co for i in tri.vertices])
            spot, _, source, gap = surface.find_nearest(Vector(at.mean(axis=0)))
            facing = np.cross(at[1] - at[0], at[2] - at[0])
            if np.linalg.norm(facing) < 1e-12:
                continue
            facing /= np.linalg.norm(facing)
            fresh = gap > 2e-5
            for p in at:
                if fresh:  # a closed cut: flat, one dot of the paint next to it
                    _, _, source, _ = surface.find_nearest(Vector(at[0]))
                    rows.append((*p, *facing, *uv[faces[source]].mean(axis=0), number))
                else:
                    w = weights(source, p)
                    n = w @ normal[faces[source]]
                    rows.append((*p, *(n / max(np.linalg.norm(n), 1e-9)), *(w @ uv[faces[source]]), number))
    rows = np.array(rows)
    _, keep, index = np.unique(np.round(rows, 5), axis=0, return_index=True, return_inverse=True)
    rows = rows[keep]
    out = np.column_stack([rows[:, 0], rows[:, 2], -rows[:, 1]]), np.column_stack([rows[:, 3], rows[:, 5], -rows[:, 4]])
    faces = index.reshape(-1, 3)
    faces = faces[(faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 0] != faces[:, 2])]
    save(path, doc, images, *out, rows[:, 6:8], faces, rows[:, 8])
    return len(faces), np.bincount(rows[:, 8].astype(int)).tolist()


def described(key):
    """The rig without its cuts, as `catalog.json` keeps it."""
    entry = RIGS.get(key)
    if entry and "parts" in entry:
        entry = dict(entry, parts=[{k: v for k, v in piece.items() if k != "cut"} for piece in entry["parts"]])
    return entry


if __name__ == "__main__":
    for file in sys.argv[sys.argv.index("--") + 1:]:
        print("RIGGED", Path(file).stem, json.dumps(rig(file, Path(file).stem.split("_")[0])))
