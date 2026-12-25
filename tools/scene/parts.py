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


def cut_round(obj, out, height, reach):
    """Cuts `obj` along a curve round its axis that lies `out` metres from it, one value for each direction, where its
    surface is within `reach` of `height`. Returns which vertices lie on the cut."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=float(np.ptp(points_of(obj), axis=0).max()) * 1e-5)
    bm.to_mesh(obj.data)
    pts = points_of(obj).astype(np.float64)
    turn, ways = np.arctan2(pts[:, 1], pts[:, 0]), np.arange(len(out)) / len(out) * math.tau
    past = np.hypot(pts[:, 0], pts[:, 1]) - np.interp(turn, ways, out, period=math.tau)
    near = np.abs(pts[:, 2] - np.interp(turn, ways, height, period=math.tau)) < reach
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


def close(bm, rim, inwards, tip):
    """Closes the opening that the corners `rim` run round, ring by ring, and takes the colour of its edge along.
    `inwards` names for a point of the edge those that follow on the way to `tip`."""
    layer = bm.loops.layers.uv.active
    rows = {corner.vert: [corner.vert, *(bm.verts.new(at) for at in inwards(corner.vert.co))] for corner in rim}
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


def seat(obj, middle=None):
    """Stands a part on its own origin. Returns where that lies in the whole model, `(x, up, z)` as the game counts."""
    pts = points_of(obj)
    low, high = pts.min(axis=0), pts.max(axis=0)
    x, y = middle if middle is not None else ((low[0] + high[0]) / 2, (low[1] + high[1]) / 2)
    move_points(obj, pts - [x, y, low[2]])
    return (float(x), float(low[2]), float(-y))


# ----------------------------------------------------------------------------------------------------------------------
# The water spirits: eyes of ink in a skin of water
# ----------------------------------------------------------------------------------------------------------------------

INK = (0.02, 0.09, 0.22)
# `(across, up, half as wide, half as tall)`: where the eyes of a whole model lie as seen from before it
EYES = {
    "29_water_spirit_mother": [(-0.236, 2.473, 0.100, 0.148), (0.236, 2.473, 0.100, 0.148)],
    "30_water_sprite_baby": [(-0.078, 0.445, 0.021, 0.042), (0.103, 0.441, 0.021, 0.042)],
}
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


def draw_eyes(obj, eyes):
    """Paints the eyes of a creature with ink. Where the model has a hole for one, it is closed first, level with the
    skin around: few triangles cannot keep it smooth."""
    for slot in obj.material_slots:
        tree = slot.material.node_tree
        for shader in [node for node in tree.nodes if node.type == "BSDF_PRINCIPLED"]:
            paint, eye, inside, mix = (tree.nodes.new(f"ShaderNode{kind}") for kind in ("RGB", "Attribute", "Math", "MixRGB"))
            paint.outputs[0].default_value = (*(((c + 0.055) / 1.055) ** 2.4 if c > 0.04045 else c / 12.92 for c in INK), 1.0)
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
    for across, up, wide, tall in eyes:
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
        if hole.any():
            # All of it goes, its walls and what hangs over them too, so that one round opening is left in the skin.
            hole = (around < 1.03 * around[hole].max()) & (below > -0.3 * tall) & (below < 2.0 * tall)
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
        around = np.hypot(a / wide, b / tall)
        for i in np.flatnonzero((around < 2.0) & (np.abs(high) < tall)):
            bm.verts[int(i)][mark] = 2.0 - around[i]
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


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


SPLITS = {
    "29_water_spirit_mother": split_mother,
    "57_crown_pedestal": split_pedestal,
}

BENDS = {
    "39_sanctuary_socket_curb": bend_curb,
}

# Hewn stone: large, level faces with narrow rounded edges. Its corners take their light from the largest face beside
# them; otherwise the rounding would run in long triangles right across the faces.
HEWN = {"39_sanctuary_socket_curb", "57_crown_pedestal"}
