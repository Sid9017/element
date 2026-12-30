"""Import a local gizmodel textured GLB using the game's matte + AO baker.

blender -b -t 4 --python-exit-code 1 -P tools/scene/import_gorge.py -- \
    --id 84_horizontal_dew_leaf --input textured.glb --out-dir output
The longest axis is one metre. Scene instances provide the actual scale.
"""
import argparse
import heapq
import json
import math
from pathlib import Path
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import import_prop as bake
from rig_gorge import combine, lathe, solid
from unroll_fern import freshen, share_of_texels, unroll


def blunt(bm):
    """Relaxes only the apex of a long, pinched fan of triangles."""
    count = 0
    for _ in range(6):
        corrections = []
        for point in bm.verts:
            if len(point.link_edges) < 3:
                continue
            ring = [e.other_vert(point).co for e in point.link_edges]
            center = sum(ring[1:], ring[0].copy()) / len(ring)
            radius = max((q - center).length for q in ring)
            if (point.co - center).length > max(0.008, 2.6 * radius):
                corrections.append((point, point.co.lerp(center, 0.7)))
        for point, value in corrections:
            point.co = value
        count += len(corrections)
        if not corrections:
            break
    return count


def remove_debris(obj, threshold):
    """Discard tiny detached triangles, never smooth the tip of a whole connected leaf."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=list(bm.verts), dist=0.00001)
    bmesh.ops.dissolve_degenerate(bm, edges=list(bm.edges), dist=0.000002)
    pending = set(bm.verts)
    islands = []
    while pending:
        seed = pending.pop()
        verts = [seed]
        for v in verts:
            for edge in v.link_edges:
                neighbour = edge.other_vert(v)
                if neighbour in pending:
                    pending.remove(neighbour)
                    verts.append(neighbour)
        area = sum(face.calc_area() for face in {f for v in verts for f in v.link_faces})
        islands.append((area, verts))
    biggest = max(area for area, _ in islands)
    remove = [v for area, verts in islands if area < threshold * biggest or len(verts) < 4 for v in verts]
    if remove:
        bmesh.ops.delete(bm, geom=remove, context='VERTS')
    count = blunt(bm)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()
    return len(remove), count


# Solid ground under floors that came out as a thin shell with holes: low and high corner of each box (x, up, z).
GROUND = {86: [((-0.112, 0.25, 0.108), (-0.01, 0.295, 0.204))]}


def shore_up(obj, low, high):
    """Adds the box to the model, painted like the floor right above it."""
    pts = bake.points_of(obj)
    mid = [(a + b) / 2 for a, b in zip(low, high)]
    nearest = int(np.linalg.norm(pts - np.array([mid[0], -mid[2], high[1]]), axis=1).argmin())
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.verts.ensure_lookup_table()
    uv = bm.loops.layers.uv.active
    paint = bm.verts[nearest].link_loops[0][uv].uv.copy()
    made = bmesh.ops.create_cube(bm, size=1)['verts']
    for v in made:
        v.co = (mid[0] + v.co.x * (high[0] - low[0]), -mid[2] + v.co.y * (high[2] - low[2]), mid[1] + v.co.z * (high[1] - low[1]))
    for face in {f for v in made for f in v.link_faces}:
        for loop in face.loops:
            loop[uv].uv = paint
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


# Openings the generator left closed.
BORE = {80: lathe((0, 0.3), (0.08, 0.3), (0.08, 0.5), (0, 0.5))}


def bore(obj, shape):
    """Cuts the opening through and paints its wall like the stone beside it."""
    pts = bake.points_of(obj)
    mesh = obj.data
    mesh.calc_loop_triangles()
    surface = BVHTree.FromPolygons([Vector(p) for p in pts], [tuple(t.vertices) for t in mesh.loop_triangles], epsilon=0.0)
    uv = mesh.uv_layers.active.data
    paint = [sum((Vector(uv[k].uv) for k in t.loops), Vector((0, 0))) / 3 for t in mesh.loop_triangles]
    cutter = solid(bpy, shape)
    combine(bpy, obj, cutter, 'DIFFERENCE')
    obj.data.polygons.foreach_set('material_index', [0] * len(obj.data.polygons))
    for k in reversed(range(1, len(obj.data.materials))):  # the cutter brought an empty slot
        obj.data.materials.pop(index=k)
    bpy.data.objects.remove(cutter)
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    layer = bm.loops.layers.uv.active
    count = 0
    for face in bm.faces:
        middle = face.calc_center_median()
        _, _, index, gap = surface.find_nearest(middle)
        if gap > 1e-4:
            count += 1
            for loop in face.loops:
                loop[layer].uv = paint[index]
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()
    print('BORED', count, 'new faces')


def fill(obj, cells=110):
    """For mounds that came out as a cracked, hollow shell: puts a solid core of the same relief right under the surface."""
    pts = bake.points_of(obj)
    mesh = obj.data
    mesh.calc_loop_triangles()
    tris = [tuple(t.vertices) for t in mesh.loop_triangles]
    surface = BVHTree.FromPolygons([Vector(p) for p in pts], tris, epsilon=0.0)
    low, high = pts.min(axis=0), pts.max(axis=0)
    xs, ys = np.linspace(low[0], high[0], cells), np.linspace(low[1], high[1], cells)
    top = np.full((cells, cells), -1.0)
    for i, x in enumerate(xs):
        for j, y in enumerate(ys):
            hit = surface.ray_cast(Vector((x, y, high[2] + 0.1)), Vector((0, 0, -1)))[0]
            if hit:
                top[i, j] = hit.z
    # A ray that slips through a crack lands on the floor or on nothing. Its neighbours know better.
    around = np.stack([np.roll(top, (a, b), (0, 1)) for a in range(-3, 4) for b in range(-3, 4)])
    usual = np.median(around, axis=0)
    top = np.where(top < usual - 0.03, usual, top)
    around = np.stack([np.roll(top, (a, b), (0, 1)) for a in (-1, 0, 1) for b in (-1, 0, 1)])
    top = around.min(axis=0) - 0.002
    solid = np.pad(top > low[2] + 0.02, 5)
    inside = np.stack([np.roll(solid, (a, b), (0, 1)) for a in range(-4, 5) for b in range(-4, 5) if a * a + b * b < 18]).all(axis=0)[5:-5, 5:-5]
    bm = bmesh.new()
    bm.from_mesh(mesh)
    uv = bm.loops.layers.uv.active
    bm.verts.ensure_lookup_table()
    floor = low[2] + 0.004
    upper, lower = {}, {}
    for i, j in zip(*np.nonzero(inside)):
        upper[i, j] = bm.verts.new((xs[i], ys[j], top[i, j]))
        lower[i, j] = bm.verts.new((xs[i], ys[j], floor))
    made, edges = [], {}
    for i in range(cells - 1):
        for j in range(cells - 1):
            ring = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            if all(k in upper for k in ring):
                made += [bm.faces.new([upper[k] for k in ring]), bm.faces.new([lower[k] for k in reversed(ring)])]
                for a, b in zip(ring, ring[1:] + ring[:1]):
                    edges[a, b] = True
    for a, b in edges:
        if (b, a) not in edges:
            made.append(bm.faces.new([upper[b], upper[a], lower[a], lower[b]]))
    bm.normal_update()
    old = mesh.uv_layers.active.data
    corners = [tuple(t.loops) for t in mesh.loop_triangles]
    for face in made:
        at = face.calc_center_median()
        if face.normal.z < -0.5:  # nobody sees the underside: one dot of the stone
            at = Vector((pts[pts[:, 0].argmax()]))
        index = surface.find_nearest(at)[2]
        paint = sum((Vector(old[k].uv) for k in corners[index]), Vector((0, 0))) / 3
        for loop in face.loops:
            loop[uv].uv = paint
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    print('FILLED', len(made), 'faces')


def mend(obj):
    """Closes what the reduction tore: doubled faces, slivers and the small holes they leave."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    for _ in range(4):
        bmesh.ops.remove_doubles(bm, verts=list(bm.verts), dist=0.0004)
        bmesh.ops.dissolve_degenerate(bm, edges=list(bm.edges), dist=0.0002)
        crowded = [f for e in bm.edges if len(e.link_faces) > 2 for f in sorted(e.link_faces, key=lambda f: f.calc_area())[:-2]]
        if crowded:
            bmesh.ops.delete(bm, geom=list(set(crowded)), context='FACES')
        torn = [e for e in bm.edges if e.is_boundary]
        if torn:
            bmesh.ops.holes_fill(bm, edges=torn, sides=24)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
        if not crowded and not any(not e.is_manifold for e in bm.edges):
            break
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    blunt(bm)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def doubled(corners, size=1024):
    """Triangles of a paint layout `(n, 3, 2)` that lie on top of one laid down before them."""
    own = np.full((size, size), -1)
    found = set()
    for i, t in enumerate(corners * size - 0.5):
        u, v = t[1] - t[0], t[2] - t[0]
        det = u[0] * v[1] - u[1] * v[0]
        lo, hi = np.maximum(np.ceil(t.min(axis=0)).astype(int), 0), np.minimum(np.floor(t.max(axis=0)).astype(int), size - 1)
        if abs(det) < 1e-6 or (hi < lo).any():
            continue
        gx, gy = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
        x, y = gx - t[0, 0], gy - t[0, 1]
        a, b = (x * v[1] - y * v[0]) / det, (u[0] * y - u[1] * x) / det
        inside = (a > 0.02) & (b > 0.02) & (a + b < 0.98)
        x, y = gx[inside], gy[inside]
        if (own[y, x] >= 0).any():
            found.add(i)
        else:
            own[y, x] = i
    return sorted(found)


def untangle(obj):
    """Smart UV Project may fold an island over itself, and then two sides of the model share their paint. Gives every such
    triangle a place of its own."""
    mesh = obj.data
    place = bake.points_of(obj)
    for turn in range(8):
        layer = mesh.uv_layers.active.data
        faces = [p for p in mesh.polygons]
        assert all(len(p.vertices) == 3 for p in faces)
        uv = np.array([[layer[i].uv for i in p.loop_indices] for p in faces])
        found = doubled(uv)
        print('OVERLAP', turn, len(found))
        if not found:
            return
        flat = np.abs(np.cross(uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0])).sum()
        solid = np.array([p.area for p in faces]).sum() * 2
        scale = math.sqrt(flat / solid)
        for k, i in enumerate(found):
            a, b, c = place[list(faces[i].vertices)]
            along = b - a
            length = max(np.linalg.norm(along), 1e-9)
            x = (c - a) @ along / length
            y = math.sqrt(max((c - a) @ (c - a) - x * x, 0))
            corner = np.array([(0, 0), (length, 0), (x, y)]) * scale + (1.1 + (k % 40) * 0.2, (k // 40) * 0.2)
            for loop, at in zip(faces[i].loop_indices, corner):
                layer[loop].uv = at
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.mode_set(mode='EDIT')
        bpy.ops.mesh.select_all(action='SELECT')
        bpy.ops.uv.select_all(action='SELECT')
        bpy.ops.uv.pack_islands(rotate=True, scale=True, margin_method='FRACTION', margin=0.004)
        bpy.ops.object.mode_set(mode='OBJECT')
    raise RuntimeError(f'{len(found)} triangles still share their paint')


# Where the eyes are looked for: least and most distance from the middle, least and most height, least depth to the front.
EYES = {68: (0.02, 0.17, 0.57, 0.79, 0.0)}
INK = np.array([0.105, 0.115, 0.135])


# Faces that came out with eyes too many or ragged ones: the box to wipe `(low, high)` in x, -z and up, and where the two eyes belong
# `(x, -z, up)` with their half width and height.
FACES = {'p73_body': (((-0.16, -0.52, 0.095), (0.16, -0.37, 0.195)), [(-0.098, -0.445, 0.146), (0.102, -0.440, 0.146)], (0.020, 0.032)),
         '77_dandelion_rotor_bug': (((-0.16, -0.40, 0.40), (0.155, -0.29, 0.62)), [(-0.097, -0.341, 0.505), (0.089, -0.343, 0.506)],
                                    (0.024, 0.046))}


def new_eyes(name, where, facing, pixels):
    """Wipes every dark smudge off a face and paints two eyes."""
    (low, high), eyes, (wide, tall) = FACES[name]
    spot = np.nan_to_num(where, nan=9.0)
    colour = pixels[:, :, :3]
    face = np.all((spot > low) & (spot < high), axis=2)
    dark = face & (colour.max(axis=2) < 0.47)
    near = dark.copy()
    for _ in range(11):  # and the soft rim round it
        near |= np.roll(near, 1, 0) | np.roll(near, -1, 0) | np.roll(near, 1, 1) | np.roll(near, -1, 1)
    near &= face
    skin = face & ~near
    steps = np.linspace(low[2], high[2], 8)
    usual = np.array([np.median(colour[skin & (np.abs(spot[:, :, 2] - s) < 0.015)], axis=0) for s in steps])
    colour[near] = np.stack([np.interp(spot[near][:, 2], steps, usual[:, k]) for k in range(3)], axis=1)
    for middle in eyes:
        off = spot - middle
        out = facing[np.linalg.norm(off, axis=2) < 0.035].mean(axis=0)
        out /= np.linalg.norm(out)
        across = np.cross((0, 0, 1), out)
        across /= np.linalg.norm(across)
        up = np.cross(out, across)
        far = np.hypot(off @ across / wide, off @ up / tall)
        here = (np.abs(off @ out) < 0.05) & (facing @ out > 0.1)
        ink = np.clip((1 - far) * wide * pixels.shape[0] / 2.2 + 0.5, 0, 1)[:, :, None] * here[:, :, None]
        colour[:] = colour * (1 - ink) + (INK + 0.05 * np.clip(off @ up / tall, 0, 1)[:, :, None]) * ink
    known = np.isfinite(where[:, :, 0]) & (spot[:, :, 0] < 5) & (colour.max(axis=2) > 0.01)
    for _ in range(6):  # the gutters between the islands of paint take the new colour of their neighbours
        for step, side in ((1, 0), (-1, 0), (1, 1), (-1, 1)):
            fresh = np.roll(known, step, side) & ~known
            colour[fresh] = np.roll(colour, step, side)[fresh]
            known |= fresh
    print('FACE', name, int(near.sum()))


def level_eyes(obj, name):
    """Takes the rims of modelled eyes down to the curve of the face, so painted ones sit on even skin."""
    (low, high), eyes, (wide, tall) = FACES[name]
    pts = bake.points_of(obj)
    edges = np.empty(len(obj.data.edges) * 2, dtype=np.int32)
    obj.data.edges.foreach_get('vertices', edges)
    a, b = edges.reshape(-1, 2).T
    near = np.min([np.hypot((pts[:, 0] - x) / (wide * 1.9), (pts[:, 2] - z) / (tall * 1.6)) for x, _, z in eyes], axis=0)
    mine = (near < 1) & np.all((pts > low) & (pts < high), axis=1)
    count = np.bincount(np.r_[a, b], minlength=len(pts))[:, None]
    for _ in range(1500):
        total = np.zeros_like(pts)
        np.add.at(total, a, pts[b])
        np.add.at(total, b, pts[a])
        pts[mine] = (total / np.maximum(count, 1))[mine]
    bake.move_points(obj, pts)
    print('LEVELLED', int(mine.sum()))


def clean_eyes(number, where, facing, pixels):
    """Finds the two smudged eyes and paints each again as one even oval with a sharp rim, on clean skin."""
    least, most, low, high, front = EYES[number]
    x, y, z = np.moveaxis(np.nan_to_num(where, nan=9.0), 2, 0)
    colour = pixels[:, :, :3]
    dark = colour.max(axis=2) < 0.36
    found = []
    for side in (-1, 1):
        near = (x * side > least) & (x * side < most) & (z > low) & (z < high) & (-y > front) & (facing[:, :, 1] < -0.1)
        spots = where[near & dark]
        for _ in range(4):  # shadows further off do not count
            middle = np.median(spots, axis=0)
            spots = spots[np.linalg.norm(spots - middle, axis=1) < 0.062]
        found.append((side, middle, spots))
    for side, middle, spots in found:
        around = np.linalg.norm(np.nan_to_num(where, nan=9.0) - middle, axis=2)
        out = facing[around < 0.03].mean(axis=0)
        out /= np.linalg.norm(out)
        across = np.cross((0, 0, 1), out)
        across /= np.linalg.norm(across)
        up = np.cross(out, across)
        a, b = (spots - middle) @ across, (spots - middle) @ up
        middle = middle + across * (np.percentile(a, 96) + np.percentile(a, 4)) / 2 + up * (np.percentile(b, 96) + np.percentile(b, 4)) / 2
        wide, tall = (np.percentile(a, 96) - np.percentile(a, 4)) / 2 * 1.03, (np.percentile(b, 96) - np.percentile(b, 4)) / 2 * 1.03
        wide = max(wide, tall * 0.62)
        off = np.nan_to_num(where, nan=9.0) - middle
        level = off @ up
        far = np.hypot(off @ across / wide, level / tall)
        here = (np.abs(off @ out) < 0.05) & (facing @ out > 0.2)
        skin = here & (far > 1.5) & (far < 2.1) & ~dark
        upper, lower = (np.median(colour[skin & (level * way > 0)], axis=0) for way in (1, -1))
        t = np.clip(level / tall * 0.4 + 0.5, 0, 1)[:, :, None]
        clean = lower + (upper - lower) * t
        halo = np.clip((1.62 - far) / 0.3, 0, 1)[:, :, None] * here[:, :, None]
        colour[:] = colour * (1 - halo) + clean * halo
        ink = np.clip((1 - far) * min(wide, tall) * pixels.shape[0] / 2.2 + 0.5, 0, 1)[:, :, None] * here[:, :, None]
        shine = INK + 0.05 * np.clip(level / tall, 0, 1)[:, :, None]
        colour[:] = colour * (1 - ink) + shine * ink
        print('EYE', number, side, middle.round(3).tolist(), 'half', round(wide, 4), round(tall, 4))


def touch_up(number, where, facing, pixels):
    """Paint the generator put in the wrong place. `where` is the spot `(x, -z, up)` of the model under each dot."""
    x, y, z = np.moveaxis(where, 2, 0)
    colour = pixels[:, :, :3]
    if number == 86:  # flecks on one side of the inner wall, and the mark of the stem in the bowl
        side, across = x + 0.04, y + 0.02
        inner = (z > 0.29) & (z < 0.7) & ((side * facing[:, :, 0] + across * facing[:, :, 1] < 0) | (facing[:, :, 2] > 0.6))
        dirty = (side < 0.02) | ((across > 0.12) & (side < 0.22))
        clean = inner & ~dirty
        steps = np.linspace(0.3, 0.69, 27)
        usual = np.array([np.median(colour[clean & (np.abs(z - s) < 0.02)], axis=0) if (clean & (np.abs(z - s) < 0.02)).sum() > 20
                          else [np.nan] * 3 for s in steps])
        known = np.isfinite(usual[:, 0])
        want = np.stack([np.interp(np.nan_to_num(z), steps[known], usual[known, k]) for k in range(3)], axis=2)
        mark = np.hypot(x + 0.07, y + 0.16) < 0.085
        wrong = inner & ((dirty & (z < 0.66)) | mark) & (np.abs(colour - want).max(axis=2) > 0.07)
        colour[wrong] = want[wrong]
        print('TOUCHED UP', int(wrong.sum()))


def repaint(low, high, pixels):
    """The baker shoots rays from a cage around the model, and under a hat or between legs they meet the neighbour first. Takes
    every dot whose colour is off from the nearest spot of the original that faces the same way instead."""
    size = pixels.shape[0]
    source = high.data
    source.calc_loop_triangles()
    tris = np.empty(len(source.loop_triangles) * 3, dtype=np.int32)
    source.loop_triangles.foreach_get('vertices', tris)
    loops = np.empty_like(tris)
    source.loop_triangles.foreach_get('loops', loops)
    tris, loops = tris.reshape(-1, 3), loops.reshape(-1, 3)
    points = bake.points_of(high)
    paint_uv = np.empty(len(source.loops) * 2, dtype=np.float32)
    source.uv_layers.active.data.foreach_get('uv', paint_uv)
    paint_uv = paint_uv.reshape(-1, 2)
    images = {n.inputs['Base Color'].links[0].from_node.image for slot in high.material_slots for n in slot.material.node_tree.nodes
              if n.type == 'BSDF_PRINCIPLED' and n.inputs['Base Color'].links}
    assert len(images) == 1, images
    image = images.pop()
    wide, tall = image.size
    paint = np.array(image.pixels[:], dtype=np.float32).reshape(tall, wide, 4)[:, :, :3]
    surface = BVHTree.FromPolygons([Vector(p) for p in points], [tuple(map(int, t)) for t in tris], epsilon=0.0)

    mesh = low.data
    mesh.calc_loop_triangles()
    place = bake.points_of(low)
    layer = mesh.uv_layers.active.data
    where, faces = np.full((size, size, 3), np.nan), np.zeros((size, size, 3))
    count = 0
    for tri in mesh.loop_triangles:
        corner = np.array([layer[i].uv for i in tri.loops]) * size - 0.5
        a, b, c = place[list(tri.vertices)]
        u, v = corner[1] - corner[0], corner[2] - corner[0]
        det = u[0] * v[1] - u[1] * v[0]
        if abs(det) < 1e-9:
            continue
        lo = np.clip(np.floor(corner.min(axis=0)).astype(int) - 2, 0, size - 1)
        hi = np.clip(np.ceil(corner.max(axis=0)).astype(int) + 2, 0, size - 1)
        gx, gy = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
        gx, gy = gx.ravel(), gy.ravel()
        x, y = gx - corner[0, 0], gy - corner[0, 1]
        s, t = (x * v[1] - y * v[0]) / det, (u[0] * y - u[1] * x) / det
        w = np.clip(np.column_stack([1 - s - t, s, t]), 0, 1)
        w /= w.sum(axis=1)[:, None]
        near = w @ corner
        own = np.hypot(near[:, 0] - gx, near[:, 1] - gy) < 1.6  # the piece itself and the rim around it
        facing = Vector(np.cross(b - a, c - a)).normalized()
        for px, py, weight in zip(gx[own], gy[own], w[own]):
            at = Vector(weight[0] * a + weight[1] * b + weight[2] * c)
            where[py, px], faces[py, px] = at, facing
            spot, normal, index, _ = surface.find_nearest(at, 0.03)
            if index is None or normal.dot(facing) < 0.2:
                spots = [h for h in surface.find_nearest_range(at, 0.02) if h[1].dot(facing) > 0.2]
                if not spots:
                    continue
                spot, normal, index, _ = min(spots, key=lambda h: h[3])
            p, q, r = points[tris[index]]
            e, f, g = q - p, r - p, np.array(spot) - p
            ee, ef, ff, ge, gf = e @ e, e @ f, f @ f, g @ e, g @ f
            area = max(ee * ff - ef * ef, 1e-18)
            k, m = (ff * ge - ef * gf) / area, (ee * gf - ef * ge) / area
            uv = (1 - k - m) * paint_uv[loops[index, 0]] + k * paint_uv[loops[index, 1]] + m * paint_uv[loops[index, 2]]
            colour = paint[min(max(int(uv[1] * tall), 0), tall - 1), min(max(int(uv[0] * wide), 0), wide - 1)]
            if np.abs(colour - pixels[py, px, :3]).max() > 0.09:
                pixels[py, px, :3] = colour
                count += 1
    head = low.name.split('_')[0]
    number = int(head) if head.isdigit() else 0
    if number == 0 and low.name in bake.HEWN:  # moss does not grow on the underside of a stone
        below = pixels[:, :, :3][(faces[:, :, 2] < -0.35)]
        green = np.clip((below[:, 1] - np.maximum(below[:, 0], below[:, 2]) + 0.01) / 0.04, 0, 1)[:, None]
        grey = below.mean(axis=1)[:, None] * np.median(below[green[:, 0] == 0] / below[green[:, 0] == 0].mean(axis=1)[:, None], axis=0)
        pixels[:, :, :3][(faces[:, :, 2] < -0.35)] = below * (1 - green) + grey * green
    touch_up(number, where, faces, pixels)
    if low.name in FACES:
        new_eyes(low.name, where, faces, pixels)
    if number in EYES:
        clean_eyes(number, where, faces, pixels)
    print('REPAINTED', count, 'dots')


def align(obj, flip):
    points = bake.points_of(obj)
    # An upright turn preserves the source normals and the ground plane.
    v = np.linalg.eigh(np.cov(points[:, :2].T))[1][:, -1]
    angle = -math.degrees(math.atan2(v[1], v[0]))
    if v[0] < 0:
        angle += 180.0
    if flip:
        angle += 180.0
    bake.move_points(obj, bake.turned(points, angle))


def lay_out_arch(obj, pts):
    """The leaf is drawn bent into a horseshoe, its tip hanging straight down. Lays it out along its midrib and bends it again as
    the low arch one can walk over, so nothing folds onto itself."""
    edges = np.empty(len(obj.data.edges) * 2, dtype=np.int32)
    obj.data.edges.foreach_get('vertices', edges)
    links = [[] for _ in pts]
    for a, b in edges.reshape(-1, 2):
        far = float(np.linalg.norm(pts[a] - pts[b])) * (1 + 40 * max(abs(pts[a, 1]), abs(pts[b, 1])))
        links[a].append((far, b))
        links[b].append((far, a))
    root, tip = int(pts[:, 0].argmin()), int(pts[:, 0].argmax())
    way, seen, queue = {}, set(), [(0.0, root, root)]
    while queue:
        far, at, before = heapq.heappop(queue)
        if at in seen:
            continue
        seen.add(at)
        way[at] = before
        if at == tip:
            break
        for step, there in links[at]:
            if there not in seen:
                heapq.heappush(queue, (far + step, there, at))
    rib = [tip]
    while rib[-1] != root:
        rib.append(way[rib[-1]])
    rib = pts[rib[::-1]][:, [0, 2]]

    def even(path, count):
        far = np.r_[0.0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
        return np.column_stack([np.interp(np.linspace(0, far[-1], count), far, path[:, k]) for k in (0, 1)]), far[-1]

    rib, _ = even(rib, 200)
    for _ in range(60):
        rib[1:-1] = 0.5 * rib[1:-1] + 0.25 * (rib[:-2] + rib[2:])
    rib, length = even(rib, 800)
    ahead = np.gradient(rib, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1)[:, None]
    outward = np.column_stack([-ahead[:, 1], ahead[:, 0]])
    side = pts[:, [0, 2]]
    out = pts.copy()
    for chunk in np.array_split(np.arange(len(pts)), 20):
        k = np.linalg.norm(side[chunk, None] - rib[None], axis=2).argmin(axis=1)
        off = side[chunk] - rib[k]
        out[chunk, 0] = k / (len(rib) - 1) + (off * ahead[k]).sum(axis=1) / length - 0.5
        out[chunk, 2] = 0.6 * (off * outward[k]).sum(axis=1) / length
    out[:, 1] *= 0.33 / np.ptp(out[:, 1])
    out[:, 2] += 0.15 * np.sin(np.pi * np.clip(out[:, 0] + 0.5, 0, 1))
    print('ARCH', length, np.ptp(out, axis=0))
    return out


def lay_out_fern(obj, pts):
    """Takes the roll out of the fern and paints its dry end green, see `unroll_fern.py`."""
    pts, share = unroll(pts)
    mesh = obj.data
    mesh.calc_loop_triangles()
    loops = np.empty(len(mesh.loop_triangles) * 3, dtype=np.int32)
    mesh.loop_triangles.foreach_get('loops', loops)
    corner = np.empty(len(mesh.loops), dtype=np.int32)
    mesh.loops.foreach_get('vertex_index', corner)
    uv = np.empty(len(mesh.loops) * 2, dtype=np.float32)
    mesh.uv_layers.active.data.foreach_get('uv', uv)
    done = set()
    for slot in obj.material_slots:
        for node in slot.material.node_tree.nodes:
            if node.type != 'BSDF_PRINCIPLED' or not node.inputs['Base Color'].links:
                continue
            image = node.inputs['Base Color'].links[0].from_node.image
            if image.name in done:
                continue
            done.add(image.name)
            size = image.size[0]
            dots = np.array(image.pixels[:], dtype=np.float32).reshape(size, size, 4)
            where = share_of_texels(uv.reshape(-1, 2), loops.reshape(-1, 3), share[corner], size)
            dots[:, :, :3] = freshen(dots[:, :, :3], where)
            image.pixels.foreach_set(dots.ravel())
            image.update()
    assert done, 'the fern has no painted colour'
    return pts


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--input', type=Path, required=True)
    parser.add_argument('--out-dir', type=Path, required=True)
    parser.add_argument('--id', required=True)
    parser.add_argument('--yaw', type=float, default=0.)
    parser.add_argument('--pitch', type=float, default=0.)
    parser.add_argument('--part', action='store_true')
    parser.add_argument('--hewn', action='store_true')
    parser.add_argument('--flip', action='store_true')
    parser.add_argument('--voxel', type=float, default=0.)
    parser.add_argument('--tris', type=int, default=4200)
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bake.configure_cycles_metal()
    scene.cycles.device = 'CPU'  # Keep Metal available for the inference queue.
    source = bake.load_raw(str(args.input.resolve()), 0)
    number = 0 if args.part else int(args.id.split('_')[0])  # a piece goes to `assemble_gorge.py` as it is
    bake.settle(source, 'max', 1.0)
    removed, tips = remove_debris(source, 0.0004 if number in (84, 85, 96, 105, 108) else 0.001)
    if number in (71, 82, 84, 85, 93, 94, 96, 101, 104):
        align(source, args.flip)
    if args.yaw:
        bake.move_points(source, bake.turned(bake.points_of(source), args.yaw))
    if args.pitch:  # drawn leaning back: brings the top forward
        a = math.radians(args.pitch)
        bake.move_points(source, bake.points_of(source) @ np.array([[1, 0, 0], [0, math.cos(a), math.sin(a)], [0, -math.sin(a), math.cos(a)]]))
    bake.settle(source, 'max', 1.0)
    if number == 77:
        level_eyes(source, args.id)
    if number == 97:
        fill(source)
    if number in BORE:
        bore(source, BORE[number])
    for low, high in GROUND.get(number, []):
        shore_up(source, low, high)
    # The painted side elevation exaggerates the arch. Store an unloaded game
    # pose, leaving thickness for the underside and the planted stem.
    if number in (84, 85, 96):
        pts = bake.points_of(source)
        if number == 85:
            pts = lay_out_arch(source, pts)
        elif number == 84:
            pts[:, 2] *= 0.42
        else:
            pts = lay_out_fern(source, pts)
        bake.move_points(source, pts)
    # Close a damaged hull before reduction; reproject the original colours below.
    if args.voxel:
        bake.HULLS[args.id] = (args.voxel, 2)
    if number in (71, 79, 80, 81, 82, 83, 92, 93):
        bake.HEWN.add(args.id)
    if args.hewn:
        bake.HEWN.add(args.id)
    bake.make_matte(source)
    info = bake.make_game_mesh(scene, args.id, source, str(args.out_dir.resolve()), args.tris, 1024, mend, untangle, repaint)
    print('IMPORT_RESULT', json.dumps(dict(info, debris_vertices=removed, relaxed_apices=tips)))


if __name__ == '__main__':
    main()
