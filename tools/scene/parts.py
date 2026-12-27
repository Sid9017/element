"""
Takes Tripo models apart, bends and paints them before `import_prop.py` reduces and bakes them.

Tripo gives one fused mesh, and the game reads nothing but rigid meshes. What moves or lights up on its own therefore
becomes a mesh of its own here (`SPLITS`), and the program moves it. Blender coordinates throughout: Z is up, a Tripo
model looks along -Y, which is +Z in the game. Lengths are metres, as the model has been scaled already.
"""

import math

import bmesh
import bpy
import numpy as np


def points_of(obj):
    pts = np.empty(len(obj.data.vertices) * 3, dtype=np.float32)
    obj.data.vertices.foreach_get("co", pts)
    return pts.reshape(-1, 3)


def move_points(obj, pts):
    obj.data.vertices.foreach_set("co", np.asarray(pts, dtype=np.float32).ravel())
    obj.data.update()


def middles_of(obj):
    """The middle of every face."""
    mid = np.empty(len(obj.data.polygons) * 3, dtype=np.float32)
    obj.data.polygons.foreach_get("center", mid)
    return mid.reshape(-1, 3)


def normals_of(obj):
    """Where every face looks."""
    look = np.empty(len(obj.data.polygons) * 3, dtype=np.float32)
    obj.data.polygons.foreach_get("normal", look)
    return look.reshape(-1, 3)


def pieces_of(obj, cut=None):
    """Which connected piece each face belongs to, `0` for the one with most faces. Seams of the texture part nothing;
    nor does anything hang together across the vertices picked by the mask `cut`."""
    pts = points_of(obj)
    grid = np.round((pts - pts.min(axis=0)) / max(float(np.ptp(pts, axis=0).max()) * 1e-5, 1e-7)).astype(np.int64)
    _, spot = np.unique(grid[:, 0] << 42 | grid[:, 1] << 21 | grid[:, 2], return_inverse=True)
    edges = np.empty(len(obj.data.edges) * 2, dtype=np.int32)
    obj.data.edges.foreach_get("vertices", edges)
    edges = edges.reshape(-1, 2)
    if cut is not None:
        edges = edges[~cut[edges].any(axis=1)]
    a, b = spot[edges[:, 0]], spot[edges[:, 1]]
    label = np.arange(spot.max() + 1)
    while True:
        low = np.minimum(label[a], label[b])
        new = label.copy()
        np.minimum.at(new, label[a], low)
        np.minimum.at(new, label[b], low)
        while not np.array_equal(new, new[new]):
            new = new[new]
        if np.array_equal(new, label):
            break
        label = new
    first = np.empty(len(obj.data.polygons), dtype=np.int32)
    obj.data.polygons.foreach_get("loop_start", first)
    corner = np.empty(len(obj.data.loops), dtype=np.int32)
    obj.data.loops.foreach_get("vertex_index", corner)
    if cut is not None:  # the first corner of each face that does not lie on the cut
        face = np.repeat(np.arange(len(first)), np.diff([*first, len(corner)]))
        free = np.flatnonzero(~cut[corner])
        first[face[free[::-1]]] = free[::-1]
    _, piece, count = np.unique(label[spot[corner[first]]], return_inverse=True, return_counts=True)
    rank = np.empty_like(count)
    rank[np.argsort(-count)] = np.arange(len(count))
    return rank[piece]


def only(obj, name, keep):
    """A copy of `obj` made of the faces picked by the mask `keep`."""
    part = obj.copy()
    part.data = obj.data.copy()
    part.name = name
    bpy.context.scene.collection.objects.link(part)
    bpy.ops.object.select_all(action="DESELECT")
    part.select_set(True)
    bpy.context.view_layer.objects.active = part
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_mode(type="FACE")
    bpy.ops.mesh.select_all(action="DESELECT")
    bpy.ops.object.mode_set(mode="OBJECT")
    part.data.polygons.foreach_set("select", ~np.asarray(keep, dtype=bool))
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.delete(type="FACE")
    bpy.ops.object.mode_set(mode="OBJECT")
    return part


def join(objs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1:
        bpy.ops.object.join()
    objs[0].name = name
    return objs[0]


def cut_off(obj, at, look):
    """Takes away what lies in front of a plane and closes the cut with a flat face in the colour of its highest spot."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=float(np.ptp(points_of(obj), axis=0).max()) * 1e-5)
    bmesh.ops.bisect_plane(bm, geom=[*bm.verts, *bm.edges, *bm.faces], plane_co=at, plane_no=look, clear_outer=True)
    rim = [e for e in bm.edges if e.is_boundary]
    lids = bmesh.ops.holes_fill(bm, edges=rim, sides=0)["faces"]
    layer = bm.loops.layers.uv.active
    for lid in lids if layer else []:
        top = max(lid.loops, key=lambda corner: corner.vert.co.z)
        uv = next(other for other in top.vert.link_loops if other.face not in lids)[layer].uv.copy()
        for corner in lid.loops:
            corner[layer].uv = uv
    bmesh.ops.triangulate(bm, faces=lids)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def cut_along(obj, past, near):
    """Cuts `obj` along the line on its surface where `past` changes its sign, as far as `near` holds. Both name a value
    for each of the points they are given. Returns which vertices lie on the cut."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=float(np.ptp(points_of(obj), axis=0).max()) * 1e-5)
    bm.to_mesh(obj.data)
    pts = points_of(obj).astype(np.float64)
    past, near = past(pts), near(pts)
    ends = np.empty(len(obj.data.edges) * 2, dtype=np.int32)
    obj.data.edges.foreach_get("vertices", ends)
    ends = ends.reshape(-1, 2)
    crossed = np.flatnonzero(near[ends].all(axis=1) & ((past[ends[:, 0]] > 0) != (past[ends[:, 1]] > 0)))
    bm.edges.ensure_lookup_table()
    fresh = set()
    for edge, (a, b) in [(bm.edges[int(i)], ends[i]) for i in crossed]:
        start = edge.verts[0] if edge.verts[0].index == a else edge.verts[1]
        fresh.add(bmesh.utils.edge_split(edge, start, float(past[a] / (past[a] - past[b])))[1])
    for face in {face for vert in fresh for face in vert.link_faces}:
        pair = [vert for vert in face.verts if vert in fresh]
        if len(pair) == 2:
            bmesh.utils.face_split(face, *pair)
    bm.verts.index_update()
    cut = np.zeros(len(bm.verts), dtype=bool)
    cut[[vert.index for vert in fresh]] = True
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()
    return cut


def cut_round(obj, out, height, reach):
    """Cuts `obj` along a curve round its axis that lies `out` metres from it, one value for each direction, where its
    surface is within `reach` of `height`. Returns which vertices lie on the cut."""
    ways = np.arange(len(out)) / len(out) * math.tau
    there = lambda pts, ring: np.interp(np.arctan2(pts[:, 1], pts[:, 0]), ways, ring, period=math.tau)
    return cut_along(obj, lambda pts: np.hypot(pts[:, 0], pts[:, 1]) - there(pts, out),
                     lambda pts: np.abs(pts[:, 2] - there(pts, height)) < reach)


def piece_at(obj, piece, spot):
    """The faces of the piece that comes closest to `spot`."""
    return piece == piece[np.argmin(((middles_of(obj) - spot) ** 2).sum(axis=1))]


def close(bm, rim, inwards, tip):
    """Closes the opening that the corners `rim` run round, ring by ring, and takes the colour of its edge along.
    `inwards` names for a point of the edge those that follow on the way to `tip`."""
    layer = bm.loops.layers.uv.active
    edge = {vert for corner in rim for vert in corner.edge.verts}
    rows = {vert: [vert, *(bm.verts.new(at) for at in inwards(vert.co))] for vert in edge}
    tip = bm.verts.new(tip)
    for corner in rim:
        past = corner.link_loop_next
        here, there = rows[corner.vert], rows[past.vert]
        for k in range(len(here)):
            if k + 1 < len(here):
                face, like = bm.faces.new((there[k], here[k], here[k + 1], there[k + 1])), (past, corner, corner, past)
            else:
                face, like = bm.faces.new((there[k], here[k], tip)), (past, corner, corner)
            for new, old in zip(face.loops, like):
                new[layer].uv = old[layer].uv


def run_on(obj, profile):
    """Goes on from the only opening of `obj` towards the axis. `profile` lists `(share of the radius, metres lower)`;
    the last share is 0."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    rim = [edge.link_loops[0] for edge in bm.edges if edge.is_boundary]
    level = sum(corner.vert.co.z for corner in rim) / len(rim)
    close(bm, rim, lambda at: [(at.x * share, at.y * share, at.z + (level - at.z) * (1.0 - share) - lower) for share, lower in profile[:-1]],
          (0.0, 0.0, level - profile[-1][1]))
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def shut(obj, tip=(0.0, 0.0, 0.0), on=(0.0, 0.0, 0.0), like=None):
    """Closes the openings of `obj` with caps in the colours of their edges, or in that of the spot `like`. From its edge
    each goes `on` as it is for so many metres, and then ends in a dome whose top lies another `tip` metres away."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=float(np.ptp(points_of(obj), axis=0).max()) * 1e-5)
    left, rims = {edge for edge in bm.edges if edge.is_boundary}, []
    while left:
        rim, todo = [], [left.pop()]
        while todo:
            edge = todo.pop()
            rim.append(edge.link_loops[0])
            more = {other for vert in edge.verts for other in vert.link_edges} & left
            left -= more
            todo += more
        rims.append((np.mean([corner.vert.co for corner in rim], axis=0), rim))
    layer, old = bm.loops.layers.uv.active, set(bm.faces)
    on, tip = np.array(on), np.array(tip)
    for heart, rim in rims:
        straight = [on * share for share in (0.5, 1.0)] if on.any() else []
        dome = lambda at: [np.array(at) + way for way in straight] + [heart + on + (np.array(at) - heart) * share + tip * math.sqrt(1.0 - share * share) for share in (0.85, 0.5)]
        close(bm, rim, dome, heart + on + tip)
    if like is not None:
        spot = min((corner for face in old for corner in face.loops), key=lambda corner: sum((a - b) ** 2 for a, b in zip(corner.vert.co, like)))
        uv = spot[layer].uv.copy()
        for face in bm.faces:
            if face not in old:
                for corner in face.loops:
                    corner[layer].uv = uv
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def paint_of(obj):
    """The colour of every face, as the texture has it in its middle."""
    image = next(node.image for slot in obj.material_slots for node in slot.material.node_tree.nodes if node.type == "TEX_IMAGE")
    wide, high = image.size
    paint = np.empty(wide * high * 4, dtype=np.float32)
    image.pixels.foreach_get(paint)
    first = np.empty(len(obj.data.polygons), dtype=np.int32)
    obj.data.polygons.foreach_get("loop_start", first)
    uv = np.empty(len(obj.data.loops) * 2, dtype=np.float32)
    obj.data.uv_layers.active.data.foreach_get("uv", uv)
    count = np.diff([*first, len(obj.data.loops)])
    middle = np.add.reduceat(uv.reshape(-1, 2), first) / count[:, None]
    column, row = np.clip((middle * [wide, high]).astype(int), 0, [wide - 1, high - 1]).T
    return paint.reshape(high, wide, 4)[row, column, :3]


def stretch(obj, wide, tall, deep):
    """Stands the model on the middle of its base and gives it these measures in metres, whatever its own are."""
    pts = points_of(obj)
    low, high = pts.min(axis=0), pts.max(axis=0)
    move_points(obj, (pts - [*(low + high)[:2] / 2, low[2]]) * (np.array([wide, deep, tall]) / (high - low)))


def turned(pts, degrees, axis=(0.0, 0.0)):
    """`pts` after a turn about the upright line through `axis`, from the front towards the right as seen from before."""
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    x, y = pts[:, 0] - axis[0], pts[:, 1] - axis[1]
    return np.column_stack([x * c - y * s + axis[0], x * s + y * c + axis[1], pts[:, 2]])


def seat(obj, middle=None):
    """Stands a part on its own origin. Returns where that lies in the whole model, `(x, up, z)` as the game counts."""
    pts = points_of(obj)
    low, high = pts.min(axis=0), pts.max(axis=0)
    x, y = middle if middle is not None else ((low[0] + high[0]) / 2, (low[1] + high[1]) / 2)
    move_points(obj, pts - [x, y, low[2]])
    return (float(x), float(low[2]), float(-y))


# ----------------------------------------------------------------------------------------------------------------------
# 27 · Waterwheel: the wheel on its axle, and the two forks the axle turns in
# ----------------------------------------------------------------------------------------------------------------------

WHEEL_HUB = (-0.003, 0.785)  # Across and up
WHEEL_ASKEW = -4.6  # The wheel does not sit square on its axle, and that is a crooked branch: here is its middle, given as how
# far before the wheel, across and up. Both are put straight, or the wheel would wobble in its forks.
WHEEL_AXLE = ((-0.80, -0.16, 0.14, 0.81), (-0.277, -0.037, 0.030, 0.085), (0.875, 0.785, 0.785, 0.760))


def split_wheel(high):
    """The wheel comes to hang on its hub: that is its origin. A second stick behind it, which leads nowhere, is left out."""
    piece, before = pieces_of(high), -middles_of(high)[:, 1]
    back, front = np.full(piece.max() + 1, np.inf), np.full(piece.max() + 1, -np.inf)
    np.minimum.at(back, piece, before)
    np.maximum.at(front, piece, before)
    is_fork = ((back > 0.5) | (front < -0.5))[piece]
    is_axle, is_stick = ((front - back > long)[piece] for long in (1.0, 0.5))
    forks, axle, wheel = only(high, "forks", is_fork), only(high, "axle", is_axle), only(high, "wheel", ~is_fork & ~is_stick)
    print(f"WHEEL forks {is_fork.sum()}, axle {is_axle.sum()}, left out {(is_stick & ~is_axle).sum()} of {len(piece)} faces")
    for part in (forks, axle):
        pts = points_of(part)
        across, up = (np.interp(-pts[:, 1], WHEEL_AXLE[0], line) for line in WHEEL_AXLE[1:])
        move_points(part, pts - np.column_stack([across, np.zeros(len(pts)), up]))
    move_points(wheel, turned(points_of(wheel) - [WHEEL_HUB[0], 0.0, WHEEL_HUB[1]], WHEEL_ASKEW))
    return [
        {"id": "27_wooden_waterwheel_mill", "mesh": join([wheel, axle], "wheel"), "tris": 3500, "stays": True},
        {"id": "27_wooden_waterwheel_mill_forks", "mesh": forks, "tris": 1100, "middle": (0.0, 0.0), "tex": 512},
    ]


# ----------------------------------------------------------------------------------------------------------------------
# The water spirits: eyes of ink in a skin of water
# ----------------------------------------------------------------------------------------------------------------------

INK = (0.02, 0.09, 0.22)
# `(across, up, half as wide, half as tall)`: where the eyes of a whole model lie as seen from before it
EYES = {
    "29_water_spirit_mother": [(-0.236, 2.473, 0.100, 0.148), (0.236, 2.473, 0.100, 0.148)],
    "30_water_sprite_baby": [(-0.078, 0.445, 0.021, 0.042), (0.103, 0.441, 0.021, 0.042)],
    "32_airy_spore_bouncer": [(-0.113, 0.649, 0.030, 0.058), (0.111, 0.649, 0.030, 0.058)],
}
OTHER_INK = {"32_airy_spore_bouncer": (0.14, 0.11, 0.07)}
# What living water is painted with: Tripo's turquoise turns to these by how bright it is.
WATERY = {"29_water_spirit_mother", "29_water_spirit_mother_skirt", "29_water_spirit_mother_ring", "30_water_sprite_baby"}
WATER = [(0.42, (0.05, 0.36, 0.82)), (0.55, (0.13, 0.58, 0.94)), (0.68, (0.30, 0.78, 0.99)), (0.78, (0.46, 0.88, 1.00)),
         (0.93, (0.60, 0.92, 1.00))]


def watery(paint):
    """The colours of living water for the baked `paint` of a water spirit. Ink stays ink."""
    bright = paint @ np.array([0.30, 0.59, 0.11], dtype=np.float32)
    levels, tones = zip(*WATER)
    water = np.stack([np.interp(bright, levels, tone) for tone in zip(*tones)], axis=-1)
    share = np.clip((bright - 0.12) / 0.16, 0.0, 1.0)[..., None]
    return np.asarray(INK) + (water - INK) * share


def draw_eyes(obj, eyes, ink=INK):
    """Paints the eyes of a creature with `ink`. Where the model has a hole for one, it is closed first, level with the
    skin around: few triangles cannot keep it smooth."""
    for slot in obj.material_slots:
        tree = slot.material.node_tree
        for shader in [node for node in tree.nodes if node.type == "BSDF_PRINCIPLED"]:
            paint, eye, inside, mix = (tree.nodes.new(f"ShaderNode{kind}") for kind in ("RGB", "Attribute", "Math", "MixRGB"))
            paint.outputs[0].default_value = (*(((c + 0.055) / 1.055) ** 2.4 if c > 0.04045 else c / 12.92 for c in ink), 1.0)
            eye.attribute_name, inside.operation, inside.inputs[1].default_value = "eye", "GREATER_THAN", 1.0
            skin = shader.inputs["Base Color"]
            tree.links.new(skin.links[0].from_socket, mix.inputs["Color1"])
            tree.links.new(paint.outputs[0], mix.inputs["Color2"])
            tree.links.new(eye.outputs["Fac"], inside.inputs[0])
            tree.links.new(inside.outputs[0], mix.inputs["Fac"])
            tree.links.new(mix.outputs[0], skin)

    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=float(np.ptp(points_of(obj), axis=0).max()) * 1e-5)
    mark = bm.verts.layers.float.new("eye")  # 2 in the middle of an eye, 1 at its edge
    for eye in eyes:
        around, high = even_out(bm, *eye)
        for i in np.flatnonzero((around < 2.0) & (np.abs(high) < eye[3])):
            bm.verts[int(i)][mark] = 2.0 - around[i]
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def wipe(obj, spots, axis=(0.0, 0.0)):
    """Takes eyes away where the model has too many: the skin around goes on over them. `spots` lists `(degrees from the
    front towards the right as seen from before, up, half as wide, half as tall)`, as they lie round the upright line
    through `axis`."""
    for way, up, wide, tall in spots:
        move_points(obj, turned(points_of(obj).astype(np.float64), -way, axis) - [*axis, 0.0])
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=float(np.ptp(points_of(obj), axis=0).max()) * 1e-5)
        even_out(bm, 0.0, up, wide, tall, wholly=True)
        bm.to_mesh(obj.data)
        bm.free()
        obj.data.update()
        move_points(obj, turned(points_of(obj).astype(np.float64) + [*axis, 0.0], way, axis))


def even_out(bm, across, up, wide, tall, wholly=False):
    """Closes the hole that the model has for an eye, level with the skin around; `wholly` lays new skin over all of the
    spot, hole or not. Returns for every vertex how far out from the middle of the eye it lies, 1 at its edge, and how
    high over the skin."""
    bm.verts.ensure_lookup_table()
    pts = np.array([vert.co for vert in bm.verts])
    # The skin around the eye as a gently bent sheet: first seen from before, then the way it looks itself
    shape = lambda a, b: np.stack([np.ones_like(a), a, b, a * a, a * b, b * b], axis=-1)
    a, b = pts[:, 0] - across, pts[:, 2] - up
    around = np.hypot(a / wide, b / tall)
    rim = (pts[:, 1] < 0.0) & (around > 1.5) & (around < 2.6)
    bend = np.linalg.lstsq(shape(a[rim], b[rim]), pts[rim, 1], rcond=None)[0]
    ahead = np.array([bend[1], -1.0, bend[2]])
    ahead /= np.linalg.norm(ahead)
    right = np.cross((0.0, 0.0, 1.0), ahead)
    right /= np.linalg.norm(right)
    frame = np.stack([right, np.cross(ahead, right), ahead])
    heart = np.array([across, bend[0], up])
    a, b, high = ((pts - heart) @ frame.T).T
    around = np.hypot(a / wide, b / tall)
    rim = (np.abs(high) < tall) & (around > 1.5) & (around < 2.6)
    bend = np.linalg.lstsq(shape(a[rim], b[rim]), high[rim], rcond=None)[0]
    skin = lambda a, b: heart + np.array([a, b, float(shape(np.float64(a), np.float64(b)) @ bend)]) @ frame

    below = shape(a, b) @ bend - high
    hole = (around < 1.5) & (below > 0.03 * tall) & (below < 2.0 * tall)
    lost = []
    if hole.any() or wholly:
        # All of it goes, its walls and what hangs over them too, so that one round opening is left in the skin.
        reach = 1.35 if wholly else 1.03 * around[hole].max()
        hole = (around < reach) & (below > -0.3 * tall) & (below < 2.0 * tall)
        lost = list({face for i in np.flatnonzero(hole) for face in bm.verts[int(i)].link_faces})
        bmesh.ops.delete(bm, geom=lost, context="FACES")
        near = lambda vert: np.linalg.norm(np.array(vert.co) - heart) < 2.0 * tall
        edges = [edge for edge in bm.edges if edge.is_boundary and near(edge.verts[0])]
        assert all(sum(edge.is_boundary for edge in vert.link_edges) == 2 for edge in edges for vert in edge.verts), "ragged opening"
        inwards = lambda at: [skin(*(frame @ (np.array(at) - heart))[:2] * share) for share in (0.75, 0.5, 0.25)]
        close(bm, [edge.link_loops[0] for edge in edges], inwards, skin(0.0, 0.0))
    print(f"EYE looks {np.round(ahead, 2).tolist()}, skin off by {np.abs(shape(a[rim], b[rim]) @ bend - high[rim]).max():.4f} m, "
          f"{len(lost)} faces of a hole closed")
    bm.verts.ensure_lookup_table()
    a, b, high = ((np.array([vert.co for vert in bm.verts]) - heart) @ frame.T).T
    return np.hypot(a / wide, b / tall), high


# ----------------------------------------------------------------------------------------------------------------------
# 29 · Water Spirit Mother: body, skirt and ring of pearls
# ----------------------------------------------------------------------------------------------------------------------

MOTHER_WAYS = 72  # Directions round her axis in which the crease between belly and skirt is looked for
MOTHER_HEM = 0.25  # The skirt reaches no higher than this share of her height
# From the crease the body goes on downwards and the skirt goes on inwards, each `(share of the radius, metres lower)`,
# so that nothing opens when she rises (`MOTHER_LIFT`). The body first narrows on as the belly does.
MOTHER_TAIL = [(0.97, 0.03), (0.94, 0.07), (0.92, 0.12), (0.90, 0.19), (0.89, 0.28), (0.87, 0.40), (0.82, 0.51),
               (0.72, 0.60), (0.50, 0.67), (0.0, 0.70)]
MOTHER_DISH = [(0.75, 0.04), (0.45, 0.07), (0.0, 0.08)]
MOTHER_PEARLS = 22


def smoothed(ring, waves):
    """A value for every direction, without what changes faster than `waves` times in one turn."""
    parts = np.fft.rfft(ring)
    parts[waves + 1:] = 0
    return np.fft.irfft(parts, len(ring))


def crease_of(mid, look, hem, ways):
    """Where the belly dips into the skirt, for every direction round the axis: how far out and how high up. Below the
    hem whatever looks up or inwards is the inside of the skirt; the crease is where that comes closest to the axis."""
    out, way = np.hypot(mid[:, 0], mid[:, 1]), np.round(np.arctan2(mid[:, 1], mid[:, 0]) / math.tau * ways).astype(int) % ways
    outward = (look[:, 0] * mid[:, 0] + look[:, 1] * mid[:, 1]) / np.maximum(out, 1e-6)
    inside = (mid[:, 2] < hem) & (look[:, 2] - outward > 0.2) & (out > 0.3)
    crease_r, crease_z = np.empty(ways), np.empty(ways)
    for w in range(ways):
        mine = np.flatnonzero(inside & (way == w))
        low = mine[out[mine] < np.percentile(out[mine], 12)]
        crease_r[w], crease_z[w] = np.percentile(out[low], 10), np.median(mid[low, 2])
    return smoothed(crease_r, 6), smoothed(crease_z, 6)


def string_of_pearls(ring):
    """The pearls of the model have run together. Puts as many clean balls in their place, side by side on a circle."""
    pts = points_of(ring)
    heart = (pts.min(axis=0) + pts.max(axis=0)) / 2
    circle = float(np.median(np.hypot(*(pts - heart)[:, :2].T)))
    size = circle * math.sin(math.pi / MOTHER_PEARLS)
    # A ball of 60 triangles: one tip over each corner of an icosahedron, one over each of its sides
    gold = (1.0 + math.sqrt(5.0)) / 2.0
    tips = np.array([p for a in (-1.0, 1.0) for b in (-gold, gold) for p in ((0.0, a, b), (a, b, 0.0), (b, 0.0, a))])
    beside = np.isclose(np.linalg.norm(tips[:, None] - tips[None], axis=2), 2.0)
    sides = [(i, j, k) for i in range(12) for j in range(i) for k in range(j) if beside[i, j] and beside[j, k] and beside[i, k]]
    ball = np.concatenate([tips, [tips[list(side)].sum(axis=0) for side in sides]])
    ball /= np.linalg.norm(ball, axis=1)[:, None]
    faces = []
    for m, one in enumerate(sides):
        for n, other in enumerate(sides[:m]):
            for tip in set(one) & set(other) if len(set(one) & set(other)) == 2 else ():
                a, b, c = tip, 12 + m, 12 + n
                faces.append((a, b, c) if np.dot(np.cross(ball[b] - ball[a], ball[c] - ball[a]), ball[a]) > 0 else (a, c, b))
    turns = np.arange(MOTHER_PEARLS) / MOTHER_PEARLS * math.tau
    middles = heart + circle * np.stack([np.cos(turns), np.sin(turns), np.zeros_like(turns)], axis=1)
    data = bpy.data.meshes.new("pearls")
    data.from_pydata(np.concatenate([middle + size * ball for middle in middles]).tolist(), [],
                     [[corner + n * len(ball) for corner in face] for n in range(MOTHER_PEARLS) for face in faces])
    # All of one colour: that of the highest spot
    top = int(np.argmax(pts[:, 2]))
    spot = next(k for k, corner in enumerate(ring.data.loops) if corner.vertex_index == top)
    layer = data.uv_layers.new(name=ring.data.uv_layers.active.name)
    layer.data.foreach_set("uv", np.tile(ring.data.uv_layers.active.data[spot].uv, len(data.loops)))
    for material in ring.data.materials:
        data.materials.append(material)
    pearls = bpy.data.objects.new("pearls", data)
    bpy.context.scene.collection.objects.link(pearls)
    print(f"PEARLS {MOTHER_PEARLS} of {2 * size:.3f} m on a circle of {circle:.3f} m")
    return pearls


def split_mother(high):
    mid, piece = middles_of(high), pieces_of(high)
    tall = mid[:, 2].max()
    ring = np.isin(piece, [n for n in range(1, piece.max() + 1) if mid[piece == n, 2].min() > 0.8 * tall])
    # Her axis is that of the belly: the model stands on the middle of its bounds, and the skirt is not quite even.
    band = ~ring & (mid[:, 2] > 0.35 * tall) & (mid[:, 2] < 0.6 * tall)
    axis = [*((np.percentile(mid[band, :2], 1, axis=0) + np.percentile(mid[band, :2], 99, axis=0)) / 2), 0.0]
    move_points(high, points_of(high) - axis)
    pearls, rest = only(high, "ring", ring), only(high, "rest", ~ring)

    out, height = crease_of(middles_of(rest), normals_of(rest), MOTHER_HEM * tall, MOTHER_WAYS)
    piece = pieces_of(rest, cut_round(rest, out, height, 0.10))
    is_body = piece == piece[np.argmax(middles_of(rest)[:, 2])]
    print(f"CREASE {out.min():.3f}..{out.max():.3f} m from the axis, {height.min():.3f}..{height.max():.3f} m up, axis off by "
          f"{axis[0]:.3f} {axis[1]:.3f}, pieces {np.bincount(piece)[:6].tolist()}")
    body, skirt = only(rest, "body", is_body), only(rest, "skirt", ~is_body)
    run_on(body, MOTHER_TAIL)
    run_on(skirt, MOTHER_DISH)
    return [
        {"id": "29_water_spirit_mother", "mesh": body, "tris": 2300},
        {"id": "29_water_spirit_mother_skirt", "mesh": skirt, "tris": 1380},
        {"id": "29_water_spirit_mother_ring", "mesh": string_of_pearls(pearls), "tris": 1320, "tex": 512},
    ]


# ----------------------------------------------------------------------------------------------------------------------
# 57 · Crown pedestal: the column, and the blossom on it that turns to gold
# ----------------------------------------------------------------------------------------------------------------------

BLOSSOM_FROM = 1.21  # The thinnest spot of the column, right below the petals


def split_pedestal(high):
    everything = np.ones(len(high.data.polygons), dtype=bool)
    column, blossom = only(high, "column", everything), only(high, "blossom", everything)
    cut_off(column, (0.0, 0.0, BLOSSOM_FROM + 0.01), (0.0, 0.0, 1.0))
    cut_off(blossom, (0.0, 0.0, BLOSSOM_FROM), (0.0, 0.0, -1.0))
    return [
        {"id": "57_crown_pedestal", "mesh": column, "tris": 900},
        {"id": "57_crown_pedestal_blossom", "mesh": blossom, "tris": 900, "tex": 512},
    ]


# ----------------------------------------------------------------------------------------------------------------------
# 39 · Socket curb: a sixth of the ring round the sanctuary pool
# ----------------------------------------------------------------------------------------------------------------------

CURB_RADIUS = 5.05  # As in `scene.rs`: middle of the ring, half its width, and how far it reaches down from its top
CURB_HALF_WIDTH = 0.40
CURB_HEIGHT = 0.88
CURB_BLOCKS = 5  # In the model: plain ones and those with a socket in turn
# Between two sockets of the ring lie two plain blocks. So the model is laid down twice, one part behind the other: first
# without its last two blocks, then without its first two. The middle one stands in both.
CURB_RUNS = [(0, 3), (2, 5)]


def arc_of(pts):
    """The arc that a curved wall follows, seen from above: `(centre, inner radius, outer radius, heading of its middle)`."""
    flat = pts[:: max(1, len(pts) // 200_000), :2].astype(np.float64)
    heart = (flat.min(axis=0) + flat.max(axis=0)) / 2
    best = None
    # Wherever it bulges to: start from both sides of either axis and keep the closest fit.
    for start in np.array([[1, 0], [-1, 0], [0, 1], [0, -1]]) * float(np.ptp(flat, axis=0).max()) * 0.6 + heart:
        centre = start
        for _ in range(60):
            off = flat - centre
            r, a = np.hypot(*off.T), np.arctan2(off[:, 1], off[:, 0])
            mid = np.arctan2(np.sin(a).mean(), np.cos(a).mean())
            a = (a - mid + math.pi) % math.tau - math.pi
            low, high = np.percentile(a, [1, 99])
            bins = np.clip(((a - low) / (high - low) * 60).astype(int), 0, 59)
            inside = (a >= low) & (a <= high)
            order = np.lexsort((r, bins))
            order = order[inside[order]]
            edge = np.flatnonzero(np.diff(bins[order])) + 1
            near = order[np.concatenate(([0], edge))]
            far = order[np.concatenate((edge - 1, [len(order) - 1]))]
            rows = np.concatenate([near, far])
            is_far = np.concatenate([np.zeros(len(near)), np.ones(len(far))])
            lhs = np.column_stack([2 * flat[rows], 1 - is_far, is_far])
            fit, *_ = np.linalg.lstsq(lhs, (flat[rows] ** 2).sum(axis=1), rcond=None)
            step = fit[:2] - centre
            centre = centre + 0.5 * step
            if np.hypot(*step) < 1e-7:
                break
        inner, outer = np.sqrt(np.maximum(fit[2:] + (fit[:2] ** 2).sum(), 1e-9))
        off = np.abs(np.hypot(*(flat[rows] - centre).T) - np.where(is_far > 0, outer, inner)).mean() / max(outer - inner, 1e-6)
        if outer > inner and (best is None or off < best[0]):
            best = (off, centre, inner, outer, mid)
    return best[1:]


def joints_of(across, angle, height, count):
    """Where the wall sinks in between its `count` blocks, and its two ends: for each the angle at a quarter and at three
    quarters of its thickness."""
    bins = 360

    def ridge(near, reach):
        band = np.abs(across - near) < reach
        low, high = np.percentile(angle[band], [0.2, 99.8])
        top = np.full(bins, -np.inf)
        np.maximum.at(top, np.clip(((angle[band] - low) / (high - low) * bins).astype(int), 0, bins - 1), height[band])
        return low, high, top

    def lowest(line, around, reach):
        low, high, top = line
        at = (around - low) / (high - low) * bins
        slots = np.arange(max(int(at - reach * bins), 0), min(int(at + reach * bins), bins))
        return low + (slots[np.argmin(top[slots])] + 0.5) / bins * (high - low)

    # A band wider than a socket: whatever that leaves standing is higher than a joint.
    middle, sides = ridge(0.5, 0.30), [ridge(0.25, 0.08), ridge(0.75, 0.08)]
    joints = [[line[0] for line in sides]]
    for k in range(1, count):
        rough = lowest(middle, middle[0] + k / count * (middle[1] - middle[0]), 0.38 / count)
        joints.append([lowest(line, rough, 0.03) for line in sides])
    return np.array([*joints, [line[1] for line in sides]])


def along(u):
    """What the start, the middle and the end of a curve through three points weigh at `u`, and how that changes."""
    return (np.column_stack([(2 * u - 1) * (u - 1), 4 * u * (1 - u), u * (2 * u - 1)]),
            np.column_stack([4 * u - 3, 4 - 8 * u, 4 * u - 1]))


class Block:
    """A block of the wall as seen from above, between two joints, each given by a point on it and its way outwards."""

    def __init__(self, start, end):
        self.joints = (start, end)
        self.out = (start[1] + end[1]) / np.linalg.norm(start[1] + end[1])

    def rough_share(self, plan):
        """How far along the block a point lies, `0..1`, whatever its sides look like."""
        past, short = (way[0] * (plan[:, 1] - at[1]) - way[1] * (plan[:, 0] - at[0]) for at, way in self.joints)
        return past / (past - short)

    def find_sides(self, plan, height):
        """Its inner and its outer face, each a curve through three points. Moss near the joints does not count."""
        u = self.rough_share(plan)
        keep = (np.abs(u - 0.5) < 0.3) & (np.abs(height - 0.5) < 0.2)
        slot, out = np.clip(((u[keep] - 0.2) / 0.6 * 24).astype(int), 0, 23), plan[keep] @ self.out
        self.sides = []
        for sign in (-1.0, 1.0):
            edge = np.full(24, -np.inf)
            np.maximum.at(edge, slot, sign * out)
            bulge = np.polyfit((np.arange(24) + 0.5) / 24 * 0.6 + 0.2, sign * edge, 2)
            curve = []
            for share in (0.0, 0.5, 1.0):
                rows = [np.array([-way[1], way[0]]) for _, way in self.joints]
                row = (1 - share) * rows[0] + share * rows[1]
                rhs = (1 - share) * rows[0] @ self.joints[0][0] + share * rows[1] @ self.joints[1][0]
                curve.append(np.linalg.solve([row, self.out], [rhs, np.polyval(bulge, share)]))
            self.sides.append(np.array(curve))

    def shares(self, plan):
        """How far along the block and how far from its inner to its outer face each point lies, `0..1` both."""
        u, v = self.rough_share(plan), np.full(len(plan), 0.5)
        near, far = self.sides
        for _ in range(12):
            here, turn = along(u)
            a, b, da, db = here @ near, here @ far, turn @ near, turn @ far
            miss = plan - a - v[:, None] * (b - a)
            du, dv = da + v[:, None] * (db - da), b - a
            det = du[:, 0] * dv[:, 1] - du[:, 1] * dv[:, 0]
            u = u + (miss[:, 0] * dv[:, 1] - miss[:, 1] * dv[:, 0]) / det
            v = v + (du[:, 0] * miss[:, 1] - du[:, 1] * miss[:, 0]) / det
        return u, v


def bend_curb(high):
    """Lays the blocks along a sixth of the ring, all at one height, and stands that on the middle of its base."""
    pts = points_of(high).astype(np.float64)
    centre, inner, outer, mid = arc_of(pts)
    off = pts[:, :2] - centre
    across = (np.hypot(*off.T) - inner) / (outer - inner)
    angle = (np.arctan2(off[:, 1], off[:, 0]) - mid + math.pi) % math.tau - math.pi
    ground, tall = pts[:, 2].min(), np.ptp(pts[:, 2])
    joints = joints_of(across, angle, pts[:, 2], CURB_BLOCKS)
    lines = []
    for turn in joints + mid:
        near, far = (centre + (inner + share * (outer - inner)) * np.array([math.cos(t), math.sin(t)])
                     for share, t in zip((0.25, 0.75), turn))
        lines.append((near, (far - near) / np.linalg.norm(far - near)))

    def block_of(plan):
        return sum((way[0] * (plan[:, 1] - at[1]) - way[1] * (plan[:, 0] - at[0]) > 0).astype(int) for at, way in lines[1:-1])

    blocks = [Block(*pair) for pair in zip(lines, lines[1:])]
    which = block_of(pts[:, :2])
    for k, block in enumerate(blocks):
        block.find_sides(pts[which == k, :2], (pts[which == k, 2] - ground) / tall)
    for one, next_one in zip(blocks, blocks[1:]):
        for side, next_side in zip(one.sides, next_one.sides):
            side[2] = next_side[0] = (side[2] + next_side[0]) / 2
    # The top of each block, beside its socket
    tops = []
    face, look = middles_of(high), normals_of(high)
    which = block_of(face[:, :2])
    for k, block in enumerate(blocks):
        up = np.flatnonzero((which == k) & (look[:, 2] > 0.9) & (face[:, 2] > ground + 0.8 * tall))
        u, v = block.shares(face[up, :2].astype(np.float64))
        tops.append(float(np.median(face[up[(np.abs(u - 0.5) < 0.38) & (np.abs(np.abs(v - 0.5) - 0.34) < 0.06)], 2])) - ground)
    print(f"CURB inner={inner:.3f} outer={outer:.3f} tops={np.round(tops, 3).tolist()} joints={np.degrees(joints).round(1).tolist()}")

    wide = math.tau / 6 / sum(end - start for start, end in CURB_RUNS)
    laid, slot = [], 0
    for start, end in CURB_RUNS:
        run = only(high, f"run{start}", np.ones(len(high.data.polygons), dtype=bool))
        for line, sign in ((lines[start], -1.0), (lines[end], 1.0)):
            if line is not lines[0] and line is not lines[-1]:
                (x, y), way = line
                cut_off(run, (x, y, 0.0), (-sign * way[1], sign * way[0], 0.0))
        at = points_of(run).astype(np.float64)
        which = np.clip(block_of(at[:, :2]), start, end - 1)
        u, v = np.empty(len(at)), np.empty(len(at))
        for k in range(start, end):
            u[which == k], v[which == k] = blocks[k].shares(at[which == k, :2])
        turn = -math.tau / 12 + (slot + which - start + u) * wide
        r = CURB_RADIUS + (v * 2 - 1) * CURB_HALF_WIDTH
        top = np.interp(which + u, np.arange(CURB_BLOCKS) + 0.5, tops)
        move_points(run, np.column_stack([r * np.cos(turn) - CURB_RADIUS, r * np.sin(turn), (at[:, 2] - ground) / top * CURB_HEIGHT]))
        laid.append(run)
        slot += end - start
    whole = join(laid, "curb")
    high.data = whole.data.copy()
    bpy.data.objects.remove(whole)


# ----------------------------------------------------------------------------------------------------------------------
# 31 · Mossy shell beetle: the shell, the head that pulls in, and twice three legs that step in turn
# ----------------------------------------------------------------------------------------------------------------------

# The model has eight legs, set anyhow, each of them thickening towards the belly. How high that hangs over the ground, by
# the distance from a point a little behind the middle; measured from there the model is a tenth longer than wide.
BEETLE_HEART, BEETLE_LONGER = 0.020, 1.076
BEETLE_BELLY = ([0.0, 0.10, 0.16, 0.20, 0.24, 0.28, 0.30, 0.32, 0.34, 0.36, 0.38],
                [0.082, 0.085, 0.092, 0.100, 0.110, 0.124, 0.135, 0.149, 0.168, 0.193, 0.193])
BEETLE_LEGS = [(0.332, -0.145), (0.343, 0.178), (0.197, 0.400), (0.0, 0.431), (-0.197, 0.398), (-0.330, 0.173), (-0.330, -0.149), (0.201, -0.346)]
BEETLE_LEG_CUT = 0.098  # So high up a leg is still thin,
BEETLE_LEG_ROOT = 0.015  # and so much below the belly nothing but legs is left.
BEETLE_BEST_LEG, BEETLE_LEG_LEANS = (-0.341, 0.180), (0.018, -0.009, 0.090)  # The longest one, and how it goes on to its hip
BEETLE_STEPS = {"legs_a": (-34, 90, -143), "legs_b": (34, -90, 143)}  # Where six like it stand, in degrees from the front
# Where the round head runs into the shell, and how far from its axis nothing but the head lies there, by the angle
BEETLE_NECK, BEETLE_NECK_UP = 0.338, 0.270
BEETLE_NECK_ROOM = [0.150, 0.140, 0.128, 0.124, 0.128, 0.140, 0.150, 0.128, 0.102, 0.093, 0.102, 0.128]
BEETLE_HEAD = 0.390  # Its middle, before that of the shell. The head looks a little aside.
BEETLE_LOOKS_ASIDE = 7.4
BEETLE_WIPED = [(-71.2, 0.286, 0.022, 0.042), (-34.5, 0.295, 0.024, 0.044), (50.0, 0.300, 0.024, 0.046)]  # Three eyes: one too many
BEETLE_EYES = [(-0.064, 0.295, 0.020, 0.040), (0.085, 0.297, 0.018, 0.040)]


def split_beetle(high):
    size = float(np.ptp(points_of(high)[:, 1]))  # Everything above is measured on a model one metre long.
    move_points(high, points_of(high) / size)

    def by_a_leg(pts):
        return (np.min([np.hypot(pts[:, 0] - x, pts[:, 1] - y) for x, y in BEETLE_LEGS], axis=0) < 0.095) & (pts[:, 2] < 0.2)

    def under_the_belly(pts):
        out = np.hypot(pts[:, 0], (pts[:, 1] - BEETLE_HEART) / BEETLE_LONGER)
        return np.interp(out, *BEETLE_BELLY) - BEETLE_LEG_ROOT - pts[:, 2]

    def by_the_neck(pts):
        x, up = pts[:, 0], pts[:, 2] - BEETLE_NECK_UP
        room = np.interp(np.arctan2(up, x), np.arange(12) / 12 * math.tau, BEETLE_NECK_ROOM, period=math.tau)
        return (np.hypot(x, up) < room) & (np.abs(pts[:, 1] + BEETLE_NECK) < 0.02)

    leg = only(high, "leg", np.ones(len(high.data.polygons), dtype=bool))
    piece = pieces_of(leg, cut_along(leg, lambda pts: BEETLE_LEG_CUT - pts[:, 2], by_a_leg))
    leg = only(leg, "leg", piece_at(leg, piece, (*BEETLE_BEST_LEG, 0.0)))
    shut(leg, (0.0, 0.0, 0.03), BEETLE_LEG_LEANS)
    piece = pieces_of(high, cut_along(high, under_the_belly, by_a_leg))
    legs = np.any([piece_at(high, piece, (x, y, 0.04)) for x, y in BEETLE_LEGS], axis=0)
    rest = only(high, "rest", ~legs)
    shut(rest)

    piece = pieces_of(rest, cut_along(rest, lambda pts: -BEETLE_NECK - pts[:, 1], by_the_neck))
    is_head = piece_at(rest, piece, (0.0, -0.5, BEETLE_NECK_UP))
    print(f"BEETLE legs {legs.sum()} faces, head {is_head.sum()} of {len(is_head)}")
    head, shell = only(rest, "head", is_head), only(rest, "shell", ~is_head)
    shut(head, (0.0, 0.05, 0.0))
    shut(shell, like=(0.0, -0.34, 0.41))  # In the shade under the rim, where the head goes in
    axis = (0.0, -BEETLE_HEAD)
    wipe(head, BEETLE_WIPED, axis)
    move_points(head, points_of(head) - [*axis, 0.0])
    draw_eyes(head, BEETLE_EYES, (0.06, 0.15, 0.14))
    move_points(head, turned(points_of(head), -BEETLE_LOOKS_ASIDE) + [*axis, 0.0])

    out = np.hypot(BEETLE_BEST_LEG[0], (BEETLE_BEST_LEG[1] - BEETLE_HEART) / BEETLE_LONGER)
    own = math.degrees(math.atan2(BEETLE_BEST_LEG[0], BEETLE_HEART - BEETLE_BEST_LEG[1]))
    one = points_of(leg) - [*BEETLE_BEST_LEG, 0.0]
    parts = [{"id": "31_mossy_shell_beetle", "mesh": shell, "tris": 1900},
             {"id": "31_mossy_shell_beetle_head", "mesh": head, "tris": 620, "tex": 512}]
    for name, ways in BEETLE_STEPS.items():
        legs = []
        for way in ways:
            foot = (out * math.sin(math.radians(way)), BEETLE_HEART - out * math.cos(math.radians(way)) * BEETLE_LONGER, 0.0)
            legs.append(only(leg, name, np.ones(len(leg.data.polygons), dtype=bool)))
            move_points(legs[-1], turned(one, way - own) + foot)
        parts.append({"id": f"31_mossy_shell_beetle_{name}", "mesh": join(legs, name), "tris": 210, "tex": 256})
    for part in parts:  # All of them keep the place they have in the whole.
        move_points(part["mesh"], points_of(part["mesh"]) * size)
        part["stays"] = True
    return parts


# ----------------------------------------------------------------------------------------------------------------------
# 33 · Floaty burr bud: the bud as it is, and what it opens into: a heart and one petal, laid round it five times
# ----------------------------------------------------------------------------------------------------------------------

BUD_WIPED = [(160.2, 0.520, 0.033, 0.063), (-159.3, 0.517, 0.033, 0.061), (-102.4, 0.531, 0.032, 0.064)]
BUD_EYES = [(-0.109, 0.517, 0.030, 0.058), (0.105, 0.518, 0.030, 0.058)]
# The petal at its back: how many degrees it spans to either side, by the height
BUD_PETAL = ([0.250, 0.300, 0.380, 0.460, 0.550, 0.630, 0.690, 0.725, 0.742], [27.0, 32.0, 36.0, 36.0, 32.5, 26.0, 17.0, 8.0, 0.0])
BUD_PETAL_THICK = 0.020
BUD_SEPALS = 0.264  # The crease between them and the bud lies right below this height.


def split_bud(high):
    size = float(np.ptp(points_of(high)[:, 2])) / 0.937
    move_points(high, points_of(high) / size)
    wipe(high, BUD_WIPED)
    paint = paint_of(high)
    hue = paint[:, 0] / np.maximum(paint[:, 1], 1e-3)  # Sepals 3.6, bud 1.8, pollen 1.1
    everything = np.ones(len(hue), dtype=bool)

    def past(pts):
        out, way = np.hypot(pts[:, 0], pts[:, 1]), np.abs(np.degrees(np.arctan2(pts[:, 0], pts[:, 1])))
        return np.maximum(np.radians(way - np.interp(pts[:, 2], *BUD_PETAL)) * out, BUD_PETAL[0][0] - pts[:, 2])

    petal = only(high, "petal", everything)
    piece = pieces_of(petal, cut_along(petal, past, lambda pts: (np.hypot(pts[:, 0], pts[:, 1]) > 0.19) & (pts[:, 1] > 0.0) & (pts[:, 2] > 0.2)))
    petal = only(petal, "petal", piece_at(petal, piece, (0.0, 0.36, 0.45)))
    outside = len(petal.data.polygons)
    thick = petal.modifiers.new("Thick", "SOLIDIFY")
    thick.thickness, thick.offset, thick.use_rim, thick.use_quality_normals = BUD_PETAL_THICK, -1.0, True, True
    bpy.ops.object.select_all(action="DESELECT")
    petal.select_set(True)
    bpy.context.view_layer.objects.active = petal
    bpy.ops.object.modifier_apply(modifier=thick.name)
    pollen = int(np.argmin(((middles_of(high) - (0.0, 0.0, 0.937)) ** 2).sum(axis=1)))
    uv = high.data.uv_layers.active.data[high.data.polygons[pollen].loop_start].uv.copy()
    for face in petal.data.polygons[outside:2 * outside]:
        for corner in face.loop_indices:
            petal.data.uv_layers.active.data[corner].uv = uv
    move_points(petal, turned(points_of(petal), 180.0))
    pts = points_of(petal)
    root = float(np.median(pts[pts[:, 2] < BUD_PETAL[0][0] + 0.01, 1]))

    sepals = only(high, "sepals", everything)
    piece = pieces_of(sepals, cut_along(sepals, lambda pts: pts[:, 2] - BUD_SEPALS, lambda pts: np.ones(len(pts), dtype=bool)))
    sepals = only(sepals, "sepals", piece_at(sepals, piece, (0.0, -0.45, 0.17)))
    shut(sepals, (0.0, 0.0, 0.01))
    ball = only(high, "ball", hue < 1.3)
    ball = only(ball, "ball", pieces_of(ball) == 0)
    shut(ball)
    ball_at = float((points_of(ball)[:, 2]).min())
    print(f"BUD petal {outside} faces, its root {-root:.3f} out, sepals {len(sepals.data.polygons)}, ball {len(ball.data.polygons)} from {ball_at * size:.3f} m up")
    draw_eyes(high, BUD_EYES, (0.11, 0.10, 0.11))
    parts = [{"id": "33_floaty_burr_bud", "mesh": high, "tris": 1900, "middle": (0.0, 0.0)},
             {"id": "33_floaty_burr_bud_petal", "mesh": petal, "tris": 230, "middle": (0.0, root * size), "tex": 256},
             {"id": "33_floaty_burr_bud_sepals", "mesh": sepals, "tris": 700, "middle": (0.0, 0.0), "tex": 512},
             {"id": "33_floaty_burr_bud_pollen", "mesh": ball, "tris": 300, "tex": 256}]
    for part in parts:
        move_points(part["mesh"], points_of(part["mesh"]) * size)
    return parts


# ----------------------------------------------------------------------------------------------------------------------
# 45 · Fragile moss pillar: only its upper half ever shows, and Hero stands on it
# ----------------------------------------------------------------------------------------------------------------------

PILLAR_FROM = 0.33  # Below it lie boulders that would be under ground.
PILLAR_WIDE, PILLAR_TALL = 2.70, 1.90
PILLAR_LEVEL = (0.945, 0.35)  # Above this height the cushions of its cap keep only this share of their relief.


def shape_pillar(high):
    pts = points_of(high)
    size = float(np.ptp(pts[:, 2]))
    move_points(high, (pts - [*(pts.min(axis=0) + pts.max(axis=0))[:2] / 2, pts[:, 2].min()]) / size)
    cut_off(high, (0.0, 0.0, PILLAR_FROM), (0.0, 0.0, -1.0))
    pts = points_of(high)
    level, share = PILLAR_LEVEL
    pts[:, 2] = np.where(pts[:, 2] > level, level + (pts[:, 2] - level) * share, pts[:, 2])
    move_points(high, pts)
    stretch(high, PILLAR_WIDE, PILLAR_TALL, PILLAR_WIDE)


# ----------------------------------------------------------------------------------------------------------------------
# 47 · Ice slalom gate: the arch, and the three drops of ice in it that tell how the run goes
# ----------------------------------------------------------------------------------------------------------------------

GATE_DROPS = [(-0.041, 0.0, 0.017), (0.005, 0.0, 0.024), (0.050, 0.0, 0.017)]  # Across, front to back, and the room round it
GATE_DROPS_FROM = 0.648


def split_gate(high):
    size = float(np.ptp(points_of(high)[:, 0]))
    by_a_drop = lambda pts: np.any([np.hypot(pts[:, 0] - x * size, pts[:, 1] - y * size) < room * size for x, y, room in GATE_DROPS], axis=0)
    piece = pieces_of(high, cut_along(high, lambda pts: GATE_DROPS_FROM * size - pts[:, 2], lambda pts: by_a_drop(pts) & (np.abs(pts[:, 2] - GATE_DROPS_FROM * size) < 0.01 * size)))
    is_drop = np.any([piece_at(high, piece, (x * size, y * size, 0.60 * size)) for x, y, _ in GATE_DROPS], axis=0)
    print(f"GATE drops {is_drop.sum()} of {len(is_drop)} faces")
    drops, gate = only(high, "drops", is_drop), only(high, "gate", ~is_drop)
    shut(drops)
    shut(gate)
    return [
        {"id": "47_ice_slalom_pine_gate", "mesh": gate, "tris": 2700, "middle": (0.0, 0.0)},
        {"id": "47_ice_slalom_pine_gate_icicles", "mesh": drops, "tris": 180, "middle": (0.0, 0.0), "tex": 256},
    ]


# ----------------------------------------------------------------------------------------------------------------------
# 51 · Stone sluice: its two posts, and the round slab between them that rolls aside
# ----------------------------------------------------------------------------------------------------------------------


def split_sluice(high):
    piece = pieces_of(high)
    is_slab = piece_at(high, piece, (0.0, 0.0, 0.6 * float(points_of(high)[:, 2].max())))
    posts, slab = only(high, "posts", ~is_slab), only(high, "slab", is_slab)
    return [
        {"id": "51_stone_sluice_gate", "mesh": posts, "tris": 1100, "middle": (0.0, 0.0)},
        {"id": "51_stone_sluice_gate_disc", "mesh": slab, "tris": 620, "tex": 512},
    ]


# ----------------------------------------------------------------------------------------------------------------------
# 52 · Dewdrop ring: the wreath, and the drops of living water on it
# ----------------------------------------------------------------------------------------------------------------------

RING_DROPS = [(0.141, -0.046, 0.144), (0.333, -0.043, 0.305), (0.437, -0.021, 0.481), (-0.217, -0.046, 0.189), (-0.323, -0.019, 0.264),
              (-0.393, -0.049, 0.421), (0.002, -0.063, 0.142)]  # Across, front to back, and how high its tip is


def split_ring(high):
    size = float(np.ptp(points_of(high)[:, 2]))
    blue = paint_of(high)[:, 2] > paint_of(high)[:, 0] + 0.12
    is_drop = np.zeros(len(blue), dtype=bool)
    piece = pieces_of(only(high, "blue", blue))
    is_drop[np.flatnonzero(blue)[piece < len(RING_DROPS)]] = True
    drops, wreath = only(high, "drops", is_drop), only(high, "wreath", ~is_drop)
    print(f"RING {len(RING_DROPS)} drops of {np.bincount(piece)[:9].tolist()} faces")
    shut(drops)
    shut(wreath)
    return [
        {"id": "52_dewdrop_ring_blossom", "mesh": wreath, "tris": 2300, "middle": (0.0, 0.0)},
        {"id": "52_dewdrop_ring_blossom_drops", "mesh": drops, "tris": 560, "middle": (0.0, 0.0), "tex": 256},
    ]


# ----------------------------------------------------------------------------------------------------------------------
# 48 · Woven root bridge: a section of it, its deck drawn wider while the roots of its railings keep their thickness
# ----------------------------------------------------------------------------------------------------------------------

BRIDGE_LONG = 5.0  # Six sections make the bridge.
BRIDGE_FREE = 0.137  # Half the deck between the railings, measured on a model one metre long
BRIDGE_HALF = 1.93  # and what it is to be in metres


def widen_bridge(high):
    stretch(high, *(float(np.ptp(points_of(high)[:, k])) / float(np.ptp(points_of(high)[:, 1])) for k in (0, 2, 1)))
    pts = points_of(high)
    aside = np.abs(pts[:, 0])
    wide = np.where(aside < BRIDGE_FREE, aside / BRIDGE_FREE * BRIDGE_HALF, BRIDGE_HALF + (aside - BRIDGE_FREE) * BRIDGE_LONG)
    move_points(high, np.column_stack([np.sign(pts[:, 0]) * wide, pts[:, 1:] * BRIDGE_LONG]))


# ----------------------------------------------------------------------------------------------------------------------
# 54 · Ruined wall: a piece of the round wall of the shell bowl
# ----------------------------------------------------------------------------------------------------------------------

WALL_RADIUS = 14.8
WALL_LONG, WALL_TALL, WALL_THICK = 4.40, 1.25, 0.85


def bend_wall(high):
    """Turns the wall across and lays it along the circle, its hollow side to the front."""
    move_points(high, turned(points_of(high), 90.0))
    stretch(high, WALL_LONG, WALL_TALL, WALL_THICK)
    pts = points_of(high)
    turn, out = pts[:, 0] / WALL_RADIUS, WALL_RADIUS + pts[:, 1]
    move_points(high, np.column_stack([out * np.sin(turn), out * np.cos(turn) - WALL_RADIUS, pts[:, 2]]))


# ----------------------------------------------------------------------------------------------------------------------
# 59 · Hollow root citadel: made to measure for its one place, where the lane leads into it and out through its doorway
# ----------------------------------------------------------------------------------------------------------------------

# The middle of its hollow, as it comes and with its longest side one metre. Angles are counted from its right side
# towards the back, in degrees.
CITADEL_MIDDLE = (-0.0102, -0.0848)
# How the wall is laid around the lane: by the angle in the raw model that of the finished one. The doorway, 15 to 49
# degrees, becomes twice as wide, and both ends make room for the lanes that pass them.
CITADEL_TURN = ((-60.0, -30.0), (-50.0, -20.0), (14.5, 61.0), (49.0, 108.5), (190.0, 195.0), (200.0, 202.0))
# By the raw angle how far from the middle the inner face of the wall is, and where that comes to be. What lies further
# in or out keeps its distance from it.
CITADEL_FACE = (
    (-50.0, 0.325), (-45.0, 0.314), (-40.0, 0.318), (-35.0, 0.333), (-30.0, 0.351), (-25.0, 0.361), (-15.0, 0.355), (-5.0, 0.341),
    (10.0, 0.330), (50.0, 0.330), (70.0, 0.340), (80.0, 0.346), (95.0, 0.361), (110.0, 0.364), (120.0, 0.355), (130.0, 0.345),
    (150.0, 0.340), (165.0, 0.328), (175.0, 0.315), (185.0, 0.305),
)
CITADEL_RADIUS, CITADEL_THICK = 6.40, 14.0
# The top of the doorway, raw and finished, in metres above the deepest foot of the wall.
CITADEL_DOOR = (0.33, 9.35)
# By the finished angle how deep the foot of the wall reaches. The ground around it climbs by five metres.
CITADEL_FOOT = (
    (-20.0, 0.0), (-14.0, 2.1), (-2.0, 2.4), (4.0, 2.7), (10.0, 3.3), (16.0, 4.2), (34.0, 4.0), (64.0, 4.1), (106.0, 4.3),
    (112.0, 4.7), (118.0, 5.6), (124.0, 6.0), (142.0, 6.0), (154.0, 5.5), (166.0, 5.0), (184.0, 4.7), (190.0, 4.0), (196.0, 3.0), (204.0, 2.1),
)
# By the finished angle how much of the raw height the wall keeps above the doorway: little there, where it would hide
# the lane behind it, and most on the left, where nobody walks behind it.
CITADEL_RISE = (
    (-20.0, 10.0), (0.0, 9.0), (20.0, 7.0), (40.0, 5.5), (60.0, 4.5), (108.0, 4.5), (125.0, 9.0), (140.0, 14.0), (155.0, 17.0), (170.0, 19.0),
    (185.0, 20.0),
)


def along(table, at):
    """Reads a table of pairs, straight lines between them."""
    return np.interp(at, *zip(*table))


def lay_out_citadel(pts):
    pts = pts - [*(pts.min(axis=0) + pts.max(axis=0))[:2] / 2, pts[:, 2].min()]
    pts = pts / np.ptp(pts, axis=0).max()
    x, y = pts[:, 0] - CITADEL_MIDDLE[0], pts[:, 1] - CITADEL_MIDDLE[1]
    raw = np.degrees(np.arctan2(y, x))
    raw = np.where(raw < -100.0, raw + 360.0, raw)
    turn = along(CITADEL_TURN, raw)
    out = CITADEL_RADIUS + (np.hypot(x, y) - along(CITADEL_FACE, raw)) * CITADEL_THICK
    foot, (door, top) = along(CITADEL_FOOT, turn), CITADEL_DOOR
    up = np.where(pts[:, 2] < door, foot + (top - foot) * pts[:, 2] / door, top + (pts[:, 2] - door) * along(CITADEL_RISE, turn))
    turn = np.radians(turn)
    return np.column_stack([out * np.cos(turn), out * np.sin(turn), up])


def bend_citadel(high):
    pts = lay_out_citadel(points_of(high).astype(np.float64))
    move_points(high, pts)
    out = np.hypot(pts[:, 0], pts[:, 1])
    draw_grain(high, np.column_stack([np.arctan2(pts[:, 1], pts[:, 0]) * CITADEL_RADIUS, pts[:, 2], out]))


# Strokes of wood grain: how many there are to a metre across the grain, along it and into the wood; between which values
# of the noise they go from dark to light; and what the colour of the model is multiplied with at either end.
GRAIN = [
    ((1.1, 0.10, 0.5), (0.36, 0.64), (0.66, 0.62, 0.64), (1.34, 1.24, 1.06)),
    ((4.6, 0.30, 0.8), (0.40, 0.58), (0.80, 0.76, 0.76), (1.10, 1.08, 1.02)),
    ((8.5, 0.42, 1.0), (0.30, 0.37), (0.50, 0.45, 0.45), (1.00, 1.00, 1.00)),
]


def draw_grain(obj, places):
    """Paints wood grain on a model that comes plain: lighter and darker strokes and a few cracks. `places` says for every
    vertex, in metres, where it lies across the grain, along it and in the depth of the wood."""
    grain = obj.data.attributes.new("grain", "FLOAT_VECTOR", "POINT")
    grain.data.foreach_set("vector", np.asarray(places, dtype=np.float32).ravel())
    for slot in obj.material_slots:
        tree = slot.material.node_tree
        for shader in [node for node in tree.nodes if node.type == "BSDF_PRINCIPLED"]:
            place = tree.nodes.new("ShaderNodeAttribute")
            place.attribute_name = "grain"
            for often, (dark, light), dark_ink, light_ink in GRAIN:
                spread, noise, stroke, ink, paint = (tree.nodes.new(f"ShaderNode{kind}") for kind in ("VectorMath", "TexNoise", "MapRange", "MixRGB", "MixRGB"))
                spread.operation, spread.inputs[1].default_value = "MULTIPLY", often
                noise.inputs["Scale"].default_value, noise.inputs["Detail"].default_value, noise.inputs["Distortion"].default_value = 1.0, 2.0, 0.5
                stroke.inputs[1].default_value, stroke.inputs[2].default_value = dark, light
                ink.inputs["Color1"].default_value, ink.inputs["Color2"].default_value = (*dark_ink, 1.0), (*light_ink, 1.0)
                paint.blend_type, paint.inputs["Fac"].default_value = "MULTIPLY", 1.0
                skin = shader.inputs["Base Color"]
                tree.links.new(place.outputs["Vector"], spread.inputs[0])
                tree.links.new(spread.outputs[0], noise.inputs["Vector"])
                tree.links.new(noise.outputs[0], stroke.inputs[0])
                tree.links.new(stroke.outputs[0], ink.inputs["Fac"])
                tree.links.new(skin.links[0].from_socket, paint.inputs["Color1"])
                tree.links.new(ink.outputs[0], paint.inputs["Color2"])
                tree.links.new(paint.outputs[0], skin)


# ----------------------------------------------------------------------------------------------------------------------
# 62 · Chime capstone: Hero stands on its middle
# ----------------------------------------------------------------------------------------------------------------------

CAPSTONE_WIDE, CAPSTONE_TALL, CAPSTONE_EVEN = 2.10, 0.24, 0.24


def even_capstone(high):
    """Presses the engraving in the middle flat, few triangles only make dents of it. Its paint stays."""
    stretch(high, CAPSTONE_WIDE, CAPSTONE_TALL, CAPSTONE_WIDE)
    pts = points_of(high)
    middle = (np.hypot(pts[:, 0], pts[:, 1]) < CAPSTONE_EVEN) & (pts[:, 2] > 0.6 * CAPSTONE_TALL)
    pts[middle, 2] = np.median(pts[middle, 2])
    move_points(high, pts)


# ----------------------------------------------------------------------------------------------------------------------
# 08 · Dew basin: the stones of its rim are hollow, and their tops lie at the bottom of the hollows
# ----------------------------------------------------------------------------------------------------------------------

BASIN_WIDE = 1.65
BASIN_RIM = (0.575, 0.80)  # The hollows reach from here to there, counted from the middle


def close_basin(high):
    """Lifts the tops of the stones out of the hollows, level with the edges round them."""
    size = np.ptp(points_of(high), axis=0)
    stretch(high, *(size[[0, 2, 1]] * BASIN_WIDE / max(size[:2])))
    # What one sees from above, all along the rim.
    ways, rungs = 720, 60
    turn, out = np.arange(ways) / ways * math.tau, np.linspace(*BASIN_RIM, rungs)
    seen = np.array([[high.ray_cast((r * math.cos(a), r * math.sin(a), 1.0), (0.0, 0.0, -1.0))[1][2] for a in turn] for r in out])
    low = seen < 0.12
    outside = np.zeros_like(low)
    outside[-1] = low[-1]
    for _ in range(rungs):
        near = outside | np.roll(outside, 1, axis=1) | np.roll(outside, -1, axis=1)
        near[1:] |= outside[:-1]
        near[:-1] |= outside[1:]
        outside = near & low
    hollow = low & ~outside
    # A skin over the hollows that hangs on their edges.
    skin = np.where(hollow, np.median(seen[~low]), seen)
    for _ in range(1500):
        tall = np.vstack([skin[:1], skin, skin[-1:]])
        skin = np.where(hollow, (tall[:-2] + tall[2:] + np.roll(skin, 1, axis=1) + np.roll(skin, -1, axis=1)) / 4, seen)
    middles, looks = middles_of(high), normals_of(high)
    first = np.empty(len(high.data.polygons), dtype=np.int32)
    high.data.polygons.foreach_get("loop_start", first)
    corner = np.empty(len(high.data.loops), dtype=np.int32)
    high.data.loops.foreach_get("vertex_index", corner)
    spots = lambda pts: (np.clip(np.round((np.hypot(pts[:, 0], pts[:, 1]) - out[0]) / (out[1] - out[0])).astype(int), 0, rungs - 1),
                         np.round(np.arctan2(pts[:, 1], pts[:, 0]) / math.tau * ways).astype(int) % ways)
    far = np.hypot(middles[:, 0], middles[:, 1])
    at = spots(middles)
    tops = (looks[:, 2] > 0.5) & (middles[:, 2] < 0.09) & (far > BASIN_RIM[0]) & (far < BASIN_RIM[1]) & (hollow[at] | (seen[at] - middles[:, 2] > 0.1))
    lifted = np.unique(corner[np.repeat(tops, np.diff([*first, len(corner)]))])
    pts = points_of(high)
    at = spots(pts[lifted])
    pts[lifted, 2] = skin[at] - np.where(hollow[at], 0.0, 0.004)
    move_points(high, pts)


SPLITS = {
    "27_wooden_waterwheel_mill": split_wheel,
    "29_water_spirit_mother": split_mother,
    "31_mossy_shell_beetle": split_beetle,
    "33_floaty_burr_bud": split_bud,
    "47_ice_slalom_pine_gate": split_gate,
    "51_stone_sluice_gate": split_sluice,
    "52_dewdrop_ring_blossom": split_ring,
    "57_crown_pedestal": split_pedestal,
}

BENDS = {
    "08_dew_stone_basin": close_basin,
    "39_sanctuary_socket_curb": bend_curb,
    "45_fragile_moss_pillar": shape_pillar,
    "48_woven_root_skybridge": widen_bridge,
    "54_ruin_curved_wall_segment": bend_wall,
    "59_hollow_root_citadel": bend_citadel,
    "62_chime_capstone": even_capstone,
}

# Hewn stone: large, level faces with narrow rounded edges. Its corners take their light from the largest face beside
# them; otherwise the rounding would run in long triangles right across the faces.
HEWN = {
    "37_cracked_stone_cage", "39_sanctuary_socket_curb", "40_dry_stone_stair_flight", "44_saddle_timber_bridge", "49_mossy_timber_dock",
    "51_stone_sluice_gate", "51_stone_sluice_gate_disc", "54_ruin_curved_wall_segment", "56_pentatonic_chime_pad", "57_crown_pedestal",
    "61_ice_start_crystal", "62_chime_capstone",
}

# The game mesh of these is a hull laid over the model, `(the size of its cells in metres, how often it is smoothed)`:
# small leaves, of which few triangles would make splinters, are only painted on it, and a hollow inside is gone.
HULLS = {"08_dew_stone_basin": (0.006, 2), "55_dense_hedge_shrub_border": (0.05, 6)}
