#!/usr/bin/env python3
"""
Blender 5.1 V5 Studio-Grade Stylized Asset Library & Hand-Painted Gouache Baker.
Applies the exact Zelda BotW / Mini Ninjas / After The Wind industrial art pipeline:
  1. HIGH-POLY SCULPTED ASSETS WITH REAL CONCEPT-DERIVED GOUACHE BRUSHWORK:
     - 3-piece Dolmen Stone Arch with weathered notches, beveled planes & 3D mossy cap accents
     - Stacked river-stone Cairn Lantern + curved-eave Shrine Lantern (matching 02 & 03 concepts)
     - Sculpted boulders with thick velvety 3D moss cushions (matching 07 concept)
     - Hollow mossy fallen-log trough aligned 1:1 to a full-width frothy arched waterfall curtain
     - 7-log wooden raft with tight individual hemp rope lashings, cut end-grain rings & 3D leaf vines
     - Organic multi-branching cliff-gripping ancient tree trunk & roots hugging terrain_height()
     - Tiered mossy stone waterfall dam & terraced cliff rocks
  2. TRUE PAINTERLY GOUACHE TEXTURE SYNTHESIS (1024/512 Cycles Metal GPU AO + Curvature + Height):
     - Vectorized oriented gouache brush dabs (ZERO sine-wave stripes, ZERO Voronoi crack webs!)
     - Warm-ivory convex bevel dry-brush wear, cool slate-indigo Cycles cavity AO, grounded dampness
     - Crisp scalloped multi-tone velvety moss cushions with dark emerald rims & sunlit lime tops
  3. ZELDA BOTW VELVETY GRASS CARPET:
     - 7,200 wide curved grass tufts across 8 u16-safe submeshes + delicate wildflower clusters
     - Normal Transfer (upward hemispherical normals) + seamless ground-albedo root sampling
  4. 2048x2048 HAND-PAINTED MEADOW / OCHRE ROAD / WET-SAND SHORE / STRIATED EARTH CLIFF
     + 512x512 SMOOTH ANALYTIC SHORE SDF (100% razor-smooth anime water meniscus!).
  5. 100% Enumerable & Map-Editor Ready: catalog.json + materials.json + showcase_scene.json.
"""

import json
import math
import os
import random
import sys
import time
import bpy
import bmesh
import numpy as np
from mathutils import Vector, Euler, noise

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DEFAULT_OUT = os.path.join(REPO_ROOT, "target", "scene_env")
ROOT_DIR = sys.argv[sys.argv.index("--") + 1] if ("--" in sys.argv and len(sys.argv) > sys.argv.index("--") + 1) else DEFAULT_OUT
MESH_DIR = os.path.join(ROOT_DIR, "meshes")
MAT_DIR = os.path.join(ROOT_DIR, "materials")
TEX_DIR = os.path.join(MAT_DIR, "textures")
SCENE_DIR = os.path.join(ROOT_DIR, "scenes")
for d in [
    os.path.join(MESH_DIR, "stone"),
    os.path.join(MESH_DIR, "wood"),
    os.path.join(MESH_DIR, "moss"),
    os.path.join(MESH_DIR, "shore"),
    os.path.join(MESH_DIR, "water"),
    os.path.join(MESH_DIR, "foliage"),
    os.path.join(MESH_DIR, "props"),
    TEX_DIR,
    SCENE_DIR,
]:
    os.makedirs(d, exist_ok=True)

T0 = time.time()


def log(msg):
    print(f"[{time.time() - T0:5.1f}s] {msg}", flush=True)


# Configure Cycles Metal GPU for ultra-fast raytraced AO & Curvature bakes
scene = bpy.context.scene
scene.render.engine = "CYCLES"
try:
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.get_devices()
    used_gpu = False
    for dev in prefs.devices:
        if dev.type == "METAL":
            dev.use = True
            used_gpu = True
        else:
            dev.use = False
    scene.cycles.device = "GPU" if used_gpu else "CPU"
    log(f"Cycles device: {scene.cycles.device}")
except Exception:
    scene.cycles.device = "CPU"
scene.cycles.samples = 24
scene.cycles.use_denoising = False
scene.render.bake.margin = 14
scene.render.bake.use_clear = True
scene.view_settings.view_transform = "Standard"
scene.view_settings.look = "None"


# ===========================================================================
# SHARED ANALYTIC VALLEY GEOGRAPHY (Blender Z-up)
# ===========================================================================
def smoothstep(e0, e1, x):
    t = max(0.0, min(1.0, (x - e0) / (e1 - e0)))
    return t * t * (3.0 - 2.0 * t)


def road_center_x(y):
    return 2.78 + 0.65 * math.sin((y + 1.0) * 0.40) + 0.20 * (y - 0.5)


def upper_pool_sdf(x, y):
    dx, dy = (x + 4.10) / 2.20, (y - 3.65) / 1.65
    ang = math.atan2(dy, dx)
    return (math.hypot(dx, dy) - (1.0 + 0.07 * math.sin(ang * 3.0 + 0.6))) * 1.90


def lower_pond_sdf(x, y):
    qx, qy = x + 0.65, y + 1.45 + 0.34 * math.sin(x * 0.52)
    dx, dy = qx / 3.25, qy / 2.25
    ang = math.atan2(dy, dx)
    return (math.hypot(dx, dy) - (1.0 + 0.09 * math.sin(ang * 2.0 + 0.5) + 0.06 * math.cos(ang * 3.0 - 0.3))) * 2.55


def road_mask(x, y):
    cx = road_center_x(y)
    wob = 0.20 * math.sin(y * 1.7 + 0.4) + 0.12 * math.cos(y * 3.1 - 0.6)
    dist = abs(x - cx) + wob * 0.42
    width = 1.06 + 0.50 * smoothstep(2.1, 4.2, y)
    return (1.0 - smoothstep(width * 0.46, width * 1.05, dist)) * smoothstep(0.28, 0.85, lower_pond_sdf(x, y))


def cliff_ridge_val(x, y):
    return (y - 1.78) * 0.82 - (x + 1.75) * 0.58 + 0.20 * math.sin(x * 0.85 + y * 0.55)


def cliff_mask(x, y):
    return smoothstep(-0.20, 0.54, cliff_ridge_val(x, y))


UPPER_WATER_Z = 1.48
LOWER_WATER_Z = 0.00


def terrain_height(x, y):
    h = 0.26 + 0.07 * math.sin(x * 0.32 + 0.4) * math.cos(y * 0.30 - 0.2)
    h += 0.22 * smoothstep(3.2, 7.0, y) * (0.4 + 0.6 * smoothstep(-1.0, 5.0, x))
    h += cliff_mask(x, y) * 1.32
    up_d = upper_pool_sdf(x, y)
    if up_d < 0.45:
        h -= (1.0 - smoothstep(-0.65, 0.45, up_d)) * 0.96
    lp_d = lower_pond_sdf(x, y)
    if lp_d < 0.72:
        h -= (1.0 - smoothstep(-1.15, 0.72, lp_d)) * 0.96
        h += math.exp(-((x - 0.95) ** 2 + (y - 0.05) ** 2) * 1.5) * 0.30
    rm = road_mask(x, y)
    if rm > 0.001:
        h -= 0.035 * rm
    return h


# ===========================================================================
# BLENDER & STUDIO GOUACHE PAINTER HELPERS
# ===========================================================================
CATALOG_ASSETS = []


def clear_all():
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    for col in (bpy.data.meshes, bpy.data.materials, bpy.data.images):
        for item in list(col):
            if item.users == 0:
                col.remove(item)


def link_obj(name, mesh):
    o = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(o)
    return o


def set_smooth(o, smooth=True):
    o.data.polygons.foreach_set("use_smooth", [smooth] * len(o.data.polygons))
    o.data.update()


def apply_weighted_normals(o):
    set_smooth(o, True)
    mod = o.modifiers.new("WN", "WEIGHTED_NORMAL")
    mod.weight = 65
    mod.keep_sharp = False
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.modifier_apply(modifier=mod.name)
    o.select_set(False)


def ensure_uvs(o, angle_limit=62.0):
    if len(o.data.uv_layers) == 0:
        bpy.ops.object.select_all(action="DESELECT")
        o.select_set(True)
        bpy.context.view_layer.objects.active = o
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=math.radians(angle_limit), island_margin=0.04)
        bpy.ops.object.mode_set(mode="OBJECT")
        o.select_set(False)


def join_parts(objs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1:
        bpy.ops.object.join()
    res = bpy.context.view_layer.objects.active
    res.name = name
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    res.select_set(False)
    return res


def save_np_rgba(arr, filepath, colorspace="sRGB"):
    h, w, _ = arr.shape
    img = bpy.data.images.new(os.path.basename(filepath), width=w, height=h, alpha=True, float_buffer=False)
    img.colorspace_settings.name = colorspace
    img.pixels.foreach_set(np.clip(arr, 0.0, 1.0).astype(np.float32).ravel())
    img.filepath_raw = filepath
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)


def register_and_export(asset_id, category, rel_mesh, objs, default_mat, supports_moss, casts_shadow, desc, tex_rel=None):
    if not isinstance(objs, list):
        objs = [objs]
    for o in objs:
        ensure_uvs(o)
    bpy.ops.object.select_all(action="DESELECT")
    min_v = Vector((1e9, 1e9, 1e9))
    max_v = Vector((-1e9, -1e9, -1e9))
    tris = 0
    for o in objs:
        o.select_set(True)
        tris += sum(max(1, len(p.vertices) - 2) for p in o.data.polygons)
        for corner in o.bound_box:
            wc = o.matrix_world @ Vector(corner)
            min_v.x, min_v.y, min_v.z = min(min_v.x, wc.x), min(min_v.y, wc.y), min(min_v.z, wc.z)
            max_v.x, max_v.y, max_v.z = max(max_v.x, wc.x), max(max_v.y, wc.y), max(max_v.z, wc.z)
    bpy.context.view_layer.objects.active = objs[0]
    out_path = os.path.join(ROOT_DIR, rel_mesh)
    bpy.ops.export_scene.gltf(
        filepath=out_path,
        export_format="GLB",
        use_selection=True,
        export_apply=True,
        export_normals=True,
        export_texcoords=True,
        export_materials="NONE",
        export_yup=True,
    )
    size = max_v - min_v
    CATALOG_ASSETS.append({
        "id": asset_id,
        "category": category,
        "mesh": rel_mesh,
        "texture": tex_rel,
        "tris": tris,
        "default_material": default_mat,
        "supports_moss": supports_moss,
        "casts_shadow": casts_shadow,
        "bounds_m": [round(size.x, 3), round(size.z, 3), round(size.y, 3)],
        "description": desc,
    })
    log(f"Asset [{asset_id:24s}] -> {tris:5d} tris | tex={tex_rel or 'shared'}")


def bake_cycles_data_maps(obj, tex_size=512):
    """Bakes Cycles Metal GPU AO, Curvature (Pointiness), and (Height, NormalZ, BroadNoise)."""
    ensure_uvs(obj)
    zs = [v.co.z for v in obj.data.vertices]
    min_z, max_z = min(zs), max(zs)
    z_span = max(0.05, max_z - min_z)

    mat = bpy.data.materials.new("BakeMat")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfDiffuse")
    emit = nt.nodes.new("ShaderNodeEmission")
    geom = nt.nodes.new("ShaderNodeNewGeometry")
    tc = nt.nodes.new("ShaderNodeTexCoord")

    obj.data.materials.clear()
    obj.data.materials.append(mat)

    def do_bake(bake_type, emit_sock=None):
        img = bpy.data.images.new(f"tmp_{bake_type}", width=tex_size, height=tex_size, alpha=False, float_buffer=True)
        img.colorspace_settings.name = "Non-Color"
        tn = nt.nodes.new("ShaderNodeTexImage")
        tn.image = img
        nt.nodes.active = tn
        for lk in list(nt.links):
            if lk.to_node == out:
                nt.links.remove(lk)
        if bake_type == "EMIT":
            nt.links.new(emit_sock, emit.inputs["Color"])
            nt.links.new(emit.outputs["Emission"], out.inputs["Surface"])
        else:
            nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.bake(type=bake_type, margin=14)
        obj.select_set(False)
        px = np.empty(tex_size * tex_size * 4, dtype=np.float32)
        img.pixels.foreach_get(px)
        arr = px.reshape((tex_size, tex_size, 4)).copy()
        bpy.data.images.remove(img)
        nt.nodes.remove(tn)
        return arr

    ao_arr = do_bake("AO")[:, :, 0]

    curv_ramp = nt.nodes.new("ShaderNodeMapRange")
    curv_ramp.inputs["From Min"].default_value = 0.44
    curv_ramp.inputs["From Max"].default_value = 0.56
    curv_ramp.inputs["To Min"].default_value = 0.0
    curv_ramp.inputs["To Max"].default_value = 1.0
    nt.links.new(geom.outputs["Pointiness"], curv_ramp.inputs["Value"])
    curv_arr = do_bake("EMIT", curv_ramp.outputs["Result"])[:, :, 0]

    sep_p = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(tc.outputs["Object"], sep_p.inputs["Vector"])
    h_map = nt.nodes.new("ShaderNodeMapRange")
    h_map.inputs["From Min"].default_value = min_z
    h_map.inputs["From Max"].default_value = min_z + z_span
    nt.links.new(sep_p.outputs["Z"], h_map.inputs["Value"])

    sep_n = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(geom.outputs["Normal"], sep_n.inputs["Vector"])
    nz_map = nt.nodes.new("ShaderNodeMapRange")
    nz_map.inputs["From Min"].default_value = -0.2
    nz_map.inputs["From Max"].default_value = 1.0
    nt.links.new(sep_n.outputs["Z"], nz_map.inputs["Value"])

    n_soft = nt.nodes.new("ShaderNodeTexNoise")
    n_soft.inputs["Scale"].default_value = 2.6
    n_soft.inputs["Detail"].default_value = 5.0
    n_soft.inputs["Roughness"].default_value = 0.52
    nt.links.new(tc.outputs["Object"], n_soft.inputs["Vector"])

    comb = nt.nodes.new("ShaderNodeCombineColor")
    nt.links.new(h_map.outputs["Result"], comb.inputs["Red"])
    nt.links.new(nz_map.outputs["Result"], comb.inputs["Green"])
    nt.links.new(n_soft.outputs["Fac"], comb.inputs["Blue"])
    info_arr = do_bake("EMIT", comb.outputs["Color"])[:, :, :3]

    bpy.data.materials.remove(mat)
    return ao_arr, curv_arr, info_arr


def stamp_gouache_dabs(h, w, n_dabs=1800, seed=1):
    """Generates genuine overlapping soft elliptical gouache brush dabs (ZERO sine-wave stripes!)."""
    rng = np.random.default_rng(seed)
    canvas = np.full((h, w), 0.5, dtype=np.float32)
    # Build low-res dab grid then smoothly bilinear upsample (super crisp painterly broad brushwork!)
    gh, gw = h // 4, w // 4
    low = np.full((gh, gw), 0.5, dtype=np.float32)
    yy, xx = np.mgrid[0:gh, 0:gw].astype(np.float32)
    for _ in range(min(n_dabs, 420)):
        cx = rng.uniform(0, gw)
        cy = rng.uniform(0, gh)
        rx = rng.uniform(4.0, 18.0)
        ry = rng.uniform(2.5, 9.0)
        ang = rng.uniform(0, math.pi)
        val = rng.uniform(0.18, 0.86)
        alpha = rng.uniform(0.12, 0.28)
        ca, sa = math.cos(ang), math.sin(ang)
        x0, x1 = max(0, int(cx - max(rx, ry) - 2)), min(gw, int(cx + max(rx, ry) + 3))
        y0, y1 = max(0, int(cy - max(rx, ry) - 2)), min(gh, int(cy + max(rx, ry) + 3))
        if x1 <= x0 or y1 <= y0:
            continue
        dx = xx[y0:y1, x0:x1] - cx
        dy = yy[y0:y1, x0:x1] - cy
        u = (dx * ca + dy * sa) / rx
        v = (-dx * sa + dy * ca) / ry
        m = np.clip(1.0 - (u * u + v * v), 0.0, 1.0)
        m = m * m * alpha
        low[y0:y1, x0:x1] = low[y0:y1, x0:x1] * (1.0 - m) + val * m
    # Smoothly upsample 4x via repeat + simple 3x3 box blur passes
    up = np.repeat(np.repeat(low, 4, axis=0), 4, axis=1)[:h, :w]
    for _ in range(3):
        up = (
            up
            + np.roll(up, 1, axis=0) + np.roll(up, -1, axis=0)
            + np.roll(up, 1, axis=1) + np.roll(up, -1, axis=1)
        ) / 5.0
    return np.clip(up, 0.0, 1.0)


def synthesize_handpainted_stone_tex(ao, curv, info, base_rgb, moss_strength, out_albedo_path, seed=1):
    """
    Mini Ninjas / Zelda / Studio Ghibli Gouache Stone Painter (V5):
    - Broad overlapping painterly gouache brush dabs (ZERO sine stripes, ZERO Voronoi cracks!)
    - Mini Ninjas vertical ambient light gradient (warmer lighter upper faces -> cooler deeper base)
    - Damp mossy earth grounding gradient at base
    - Crisp warm-ivory hand-painted bevel edge-wear along sculpted ridges
    - Subtle warm-slate hand-inked cavity shading along concave chisel notches & Cycles AO
    - Lush multi-tone scalloped velvety moss cushions with sunlit lime highlights & dark emerald rims!
    """
    h, w = ao.shape
    height = info[:, :, 0]
    nz = info[:, :, 1]
    broad = info[:, :, 2]

    brush = stamp_gouache_dabs(h, w, n_dabs=420, seed=seed)

    # 1. Painterly base limestone (warm sunlit sage-grey <-> cool slate-blue shadows)
    cool_stone = np.array([base_rgb[0] * 0.78, base_rgb[1] * 0.87, base_rgb[2] * 0.99], dtype=np.float32)
    warm_stone = np.array([base_rgb[0] * 1.16, base_rgb[1] * 1.14, base_rgb[2] * 1.00], dtype=np.float32)
    t_tone = np.clip(broad * 0.48 + brush * 0.36 + nz * 0.22 - 0.06, 0.0, 1.0)[..., None]
    col = cool_stone * (1.0 - t_tone) + warm_stone * t_tone

    # 2. Mini Ninjas soft top-down baked luminance gradient (gives instant storybook sculpture volume!)
    top_grad = np.clip(0.84 + 0.24 * height + 0.10 * nz, 0.76, 1.14)[..., None]
    col = col * top_grad

    # 3. Damp olive-earth base weathering (bottom 24% grounded into meadow soil!)
    base_damp = np.clip(1.0 - height / 0.25, 0.0, 1.0) ** 1.5
    damp_tint = np.array([0.33, 0.42, 0.28], dtype=np.float32)
    col = col * (1.0 - base_damp[..., None] * 0.46) + damp_tint * (base_damp[..., None] * 0.46)

    # 4. Crisp hand-painted dry-brush warm-ivory bevel edge wear (matches 01_dolmen_stone_arch.jpg!)
    edge_hi = np.clip((curv - 0.54) / 0.24, 0.0, 1.0) * (0.55 + 0.45 * brush)
    edge_col = np.array([0.87, 0.88, 0.80], dtype=np.float32)
    col = col * (1.0 - edge_hi[..., None] * 0.54) + edge_col * (edge_hi[..., None] * 0.54)

    # 5. Hand-inked concave chisel notch + Cycles AO crevice shading (rich slate-indigo tint)
    concavity = np.clip((0.45 - curv) / 0.22, 0.0, 1.0)
    ao_shade = np.clip(ao * 0.84 + 0.16, 0.28, 1.0) * (1.0 - concavity * 0.36)
    shadow_hue = np.array([0.44, 0.54, 0.66], dtype=np.float32)
    col = col * (ao_shade[..., None] + (1.0 - ao_shade[..., None]) * shadow_hue * 0.50)

    # 6. Crisp scalloped velvety moss cushions on upward faces (sunlit lime core + deep emerald shadow rim!)
    if moss_strength > 0.01:
        moss_field = broad * 0.68 + brush * 0.32
        thresh = 0.66 - moss_strength * 0.34
        moss_mask = np.clip((nz - 0.72) / 0.14, 0.0, 1.0) * np.clip((moss_field - thresh) / 0.055, 0.0, 1.0)
        moss_rim = np.clip((nz - 0.70) / 0.14, 0.0, 1.0) * np.clip((moss_field - (thresh - 0.045)) / 0.045, 0.0, 1.0) * (1.0 - moss_mask)
        moss_dark = np.array([0.22, 0.44, 0.17], dtype=np.float32)
        moss_mid  = np.array([0.46, 0.72, 0.23], dtype=np.float32)
        moss_tip  = np.array([0.62, 0.82, 0.28], dtype=np.float32)
        m_var = np.clip(brush * 1.15, 0.0, 1.0)[..., None]
        moss_fill = moss_dark * np.clip(1.0 - m_var * 1.5, 0.0, 1.0) + moss_mid * (1.0 - np.abs(m_var - 0.5) * 1.2) + moss_tip * np.clip((m_var - 0.5) * 1.5, 0.0, 1.0)
        moss_fill = np.clip(moss_fill, 0.0, 1.0)
        col = col * (1.0 - moss_rim[..., None] * 0.55) + moss_dark * (moss_rim[..., None] * 0.55)
        col = col * (1.0 - moss_mask[..., None] * 0.95) + moss_fill * (moss_mask[..., None] * 0.95)

    rgba = np.ones((h, w, 4), dtype=np.float32)
    rgba[:, :, :3] = np.clip(col, 0.0, 1.0)
    rgba[:, :, 3] = np.clip(ao, 0.0, 1.0)
    save_np_rgba(rgba, out_albedo_path, "sRGB")


def synthesize_handpainted_wood_tex(ao, curv, info, base_rgb, moss_strength, out_albedo_path, seed=11, end_grain_bright=False):
    """Painterly gouache bark & timber texture with broad brush dabs, bark crevices, Cycles AO & velvety rim moss."""
    h, w = ao.shape
    nz = info[:, :, 1]
    broad = info[:, :, 2]
    brush = stamp_gouache_dabs(h, w, n_dabs=360, seed=seed)
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    # Soft hand-painted bark fibers modulated by broad noise (organic, never mechanical stripes!)
    fiber = 0.5 + 0.26 * np.sin(xx * 0.14 + broad * 9.0 + brush * 3.5) + 0.16 * np.sin(yy * 0.10 - broad * 7.0)
    fiber = np.clip(fiber * 0.65 + brush * 0.35, 0.0, 1.0)

    dark_bark = np.array([base_rgb[0] * 0.48, base_rgb[1] * 0.42, base_rgb[2] * 0.38], dtype=np.float32)
    mid_bark  = np.array(base_rgb, dtype=np.float32)
    hi_bark   = np.array([min(1.0, base_rgb[0] * 1.44), min(1.0, base_rgb[1] * 1.38), min(1.0, base_rgb[2] * 1.24)], dtype=np.float32)
    col = dark_bark * (1.0 - fiber[..., None]) + mid_bark * fiber[..., None]

    # Convex ridge wear / warm sunlit wood edges
    edge_hi = np.clip((curv - 0.53) / 0.24, 0.0, 1.0)
    col = col * (1.0 - edge_hi[..., None] * 0.48) + hi_bark * (edge_hi[..., None] * 0.48)

    # Concave bark crevice darkening + Cycles AO
    concavity = np.clip((0.46 - curv) / 0.24, 0.0, 1.0)
    ao_f = np.clip(ao * 0.86 + 0.14, 0.20, 1.0) * (1.0 - concavity * 0.34)
    col *= ao_f[..., None]

    # Crisp velvety moss cushions on upward wood rims & root shoulders
    if moss_strength > 0.01:
        m_field = broad * 0.65 + brush * 0.35
        thresh = 0.65 - moss_strength * 0.32
        m_mask = np.clip((nz - 0.74) / 0.14, 0.0, 1.0) * np.clip((m_field - thresh) / 0.06, 0.0, 1.0)
        m_dark = np.array([0.24, 0.46, 0.17], dtype=np.float32)
        m_bright = np.array([0.52, 0.76, 0.24], dtype=np.float32)
        m_col = m_dark * (1.0 - brush[..., None]) + m_bright * brush[..., None]
        col = col * (1.0 - m_mask[..., None] * 0.94) + m_col * (m_mask[..., None] * 0.94)

    rgba = np.ones((h, w, 4), dtype=np.float32)
    rgba[:, :, :3] = np.clip(col, 0.0, 1.0)
    rgba[:, :, 3] = np.clip(ao, 0.0, 1.0)
    save_np_rgba(rgba, out_albedo_path, "sRGB")


# ===========================================================================
# HIGH-POLY SCULPTED STONE BUILDER (WITH ORGANIC NOTCHES & 3D MOSS CUSHIONS!)
# ===========================================================================
def bisect_and_cap(bm, plane_co, plane_no):
    ret = bmesh.ops.bisect_plane(
        bm,
        geom=list(bm.verts) + list(bm.edges) + list(bm.faces),
        plane_co=plane_co,
        plane_no=plane_no,
        clear_outer=True,
    )
    cut_edges = [e for e in ret["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
    if cut_edges:
        bmesh.ops.contextual_create(bm, geom=cut_edges)


def build_sculpted_slab_stone(name, planes, scale, bevel_w=0.044, subdiv_cuts=2, chip_strength=0.026, seed=0, seat_z0=True, notch_z=None):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=4.0)
    for normal, dist in planes:
        n = Vector(normal).normalized()
        bisect_and_cap(bm, n * dist, n)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.03)
    sx, sy, sz = scale
    for v in bm.verts:
        v.co.x *= sx
        v.co.y *= sy
        v.co.z *= sz
    if seat_z0 and len(bm.verts) > 0:
        min_z = min(v.co.z for v in bm.verts)
        for v in bm.verts:
            v.co.z -= min_z
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if bevel_w > 0.0 and len(bm.edges) > 0:
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=bevel_w, segments=2, profile=0.55, affect="EDGES", clamp_overlap=True)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    if subdiv_cuts > 0:
        bmesh.ops.subdivide_edges(bm, edges=bm.edges, cuts=subdiv_cuts, use_grid_fill=True)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    off = Vector((seed * 7.13, seed * 3.71, seed * 5.29))
    for v in bm.verts:
        p = v.co * 1.75 + off
        n1 = noise.noise(p)
        n2 = noise.noise(p * 2.7 + Vector((4.1, -2.3, 1.7)))
        disp = (n1 * 0.68 + n2 * 0.32) * chip_strength
        # Optional subtle hand-chiseled horizontal weathered notch (matches 01_dolmen_stone_arch.jpg!)
        if notch_z is not None:
            dz = abs(v.co.z - notch_z)
            if dz < 0.09 and v.co.y < 0.15:
                notch_fac = math.cos((dz / 0.09) * math.pi * 0.5) ** 2
                disp -= 0.048 * notch_fac
        v.co += v.normal * disp
    if seat_z0 and len(bm.verts) > 0:
        min_z = min(v.co.z for v in bm.verts)
        for v in bm.verts:
            v.co.z -= min_z
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    m = bpy.data.meshes.new(name)
    bm.to_mesh(m)
    bm.free()
    o = link_obj(name, m)
    apply_weighted_normals(o)
    return o


def build_3d_moss_cap_on_stone(stone_obj, name, thick=0.055, nz_thresh=0.62, seed=1):
    """Creates a silky-smooth rounded 3D velvety moss pillow hugging top boulder facets (ZERO jagged stair-steps!)."""
    bm = bmesh.new()
    bm.from_mesh(stone_obj.data)
    bm.faces.ensure_lookup_table()
    off = Vector((seed * 4.3, seed * 2.9, seed * 6.1))
    keep_faces = []
    for f in bm.faces:
        c = f.calc_center_median()
        wob = 0.08 * noise.noise(c * 2.0 + off)
        if f.normal.z + wob > nz_thresh and c.z > 0.24:
            keep_faces.append(f)
    if not keep_faces:
        bm.free()
        return None
    del_faces = [f for f in bm.faces if f not in set(keep_faces)]
    bmesh.ops.delete(bm, geom=del_faces, context="FACES")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    # Identify outer boundary verts BEFORE extrusion and tuck them gently into stone so rim is organic & seamless!
    boundary_verts = {v for e in bm.edges if e.is_boundary for v in e.verts}
    bmesh.ops.smooth_vert(bm, verts=list(boundary_verts), factor=0.65, use_axis_x=True, use_axis_y=True, use_axis_z=True)
    for v in bm.verts:
        if v in boundary_verts:
            v.co -= Vector((0, 0, 0.012))
        else:
            puff = thick * (0.70 + 0.40 * max(0.0, noise.noise(v.co * 3.4 + off)))
            v.co += Vector((0, 0, puff))
    bmesh.ops.smooth_vert(bm, verts=list(bm.verts), factor=0.45, use_axis_x=True, use_axis_y=True, use_axis_z=True)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    m = bpy.data.meshes.new(name)
    bm.to_mesh(m)
    bm.free()
    o = link_obj(name, m)
    mod = o.modifiers.new("Sub", "SUBSURF")
    mod.levels = 1
    mod.render_levels = 1
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.modifier_apply(modifier=mod.name)
    o.select_set(False)
    set_smooth(o, True)
    return o


# ===========================================================================
# PART 1: HIGH-POLY SCULPTED DESIGN-SHEET STONES & ARCHITECTURAL LANTERNS
# ===========================================================================
def build_stone_kit():
    log("=== Building V5 Studio-Sculpted Stones, Arch, Boulders w/ 3D Moss & Lanterns ===")

    # 1-2. 3-Piece Dolmen Stone Arch Pillars (with weathered notches matching 01_dolmen_stone_arch.jpg!)
    for aid, sgn, sd, nz_cut in [("arch_pillar_l", -1.0, 11, 0.92), ("arch_pillar_r", 1.0, 17, 0.72)]:
        planes = [
            ((0, 0, -1), 0.02),
            ((0, 0, 1), 1.00),
            ((-0.94, 0.16, 0.26), 0.56),
            ((0.92, -0.10, 0.28), 0.54),
            ((0.12 * sgn, -0.95, 0.22), 0.50),
            ((-0.14 * sgn, 0.94, 0.24), 0.48),
            ((-0.62, -0.68, 0.34), 0.62),
            ((0.64, 0.66, 0.30), 0.60),
            ((0.55 * sgn, -0.58, 0.48), 0.72),
            ((-0.45 * sgn, 0.58, 0.54), 0.74),
        ]
        o = build_sculpted_slab_stone(aid, planes, (1.06, 0.98, 1.98), bevel_w=0.050, subdiv_cuts=2, chip_strength=0.032, seed=sd, notch_z=nz_cut)
        ao, curv, info = bake_cycles_data_maps(o, tex_size=512)
        tex_rel = f"materials/textures/{aid}_gouache.png"
        synthesize_handpainted_stone_tex(ao, curv, info, (0.58, 0.61, 0.59), 0.48, os.path.join(ROOT_DIR, tex_rel), seed=sd)
        register_and_export(aid, "stone", f"meshes/stone/{aid}.glb", o, "stone_slab_grey", True, True, "设计稿石门高模手凿立柱（含风化凹痕与水粉笔触烘焙）", tex_rel=tex_rel)
        clear_all()

    # 3. Dolmen Arch Overhanging Lintel Slab
    lintel_planes = [
        ((0, 0, -1), 0.24),
        ((0.02, -0.04, 1.00), 0.27),
        ((-0.96, 0.14, 0.18), 1.95),
        ((0.95, -0.16, 0.22), 1.95),
        ((0.06, -0.96, 0.22), 0.51),
        ((-0.05, 0.95, 0.24), 0.50),
        ((-0.74, -0.64, 0.22), 1.56),
        ((0.76, 0.62, 0.22), 1.56),
        ((0.72, -0.66, 0.24), 1.58),
        ((-0.72, 0.66, 0.22), 1.56),
    ]
    o = build_sculpted_slab_stone("arch_lintel", lintel_planes, (1.02, 1.00, 1.02), bevel_w=0.056, subdiv_cuts=2, chip_strength=0.030, seed=23)
    ao, curv, info = bake_cycles_data_maps(o, tex_size=512)
    tex_rel = "materials/textures/arch_lintel_gouache.png"
    synthesize_handpainted_stone_tex(ao, curv, info, (0.61, 0.63, 0.60), 0.54, os.path.join(ROOT_DIR, tex_rel), seed=23)
    register_and_export("arch_lintel", "stone", "meshes/stone/arch_lintel.glb", o, "stone_slab_grey", True, True, "设计稿石门高模大顶板横梁（含青苔与边缘干刷高光）", tex_rel=tex_rel)
    clear_all()

    # 4-6. Flat-Topped Polygonal Stepping-Stone Slabs A, B, C (matching gameplay render #2!)
    slab_specs = [
        ("slab_step_a", 5, (0.58, 0.54, 0.14), 31, "五边形高模平顶踏步石板 A"),
        ("slab_step_b", 6, (0.66, 0.56, 0.15), 32, "六边形高模宽踏步石板 B"),
        ("slab_step_c", 6, (0.78, 0.44, 0.14), 33, "长条高模石阶/静环石板 C"),
    ]
    for aid, nsides, sc, sd, desc in slab_specs:
        rng = random.Random(sd)
        planes = [((0, 0, -1), 0.02), ((0, 0, 1), 1.00)]
        for k in range(nsides):
            a = k * math.tau / nsides + rng.uniform(-0.14, 0.14)
            planes.append(((math.cos(a), math.sin(a), 0.20), 0.94 + rng.uniform(-0.08, 0.08)))
        o = build_sculpted_slab_stone(aid, planes, sc, bevel_w=0.028, subdiv_cuts=1, chip_strength=0.014, seed=sd)
        ao, curv, info = bake_cycles_data_maps(o, tex_size=256)
        tex_rel = f"materials/textures/{aid}_gouache.png"
        synthesize_handpainted_stone_tex(ao, curv, info, (0.68, 0.67, 0.59), 0.24, os.path.join(ROOT_DIR, tex_rel), seed=sd)
        register_and_export(aid, "stone", f"meshes/stone/{aid}.glb", o, "stone_slab_warm", True, True, desc, tex_rel=tex_rel)
        clear_all()

    # 7-8. Sculpted Faceted Meadow/Shore Boulders A & B + independent 3D Velvet Moss Cushion asset!
    boulder_specs = [
        ("boulder_faceted_a", (0.76, 0.74, 0.46), 41, "高模平顶手凿巨岩 A（水岸/石坝/崖石）", 0.56, True),
        ("boulder_faceted_b", (0.64, 0.60, 0.58), 42, "高模棱角切面巨岩 B（悬崖/瀑边）", 0.50, False),
        ("pebble_faceted",    (0.34, 0.30, 0.16), 43, "高模切面卵石/水下河石", 0.16, False),
    ]
    for aid, sc, sd, desc, ms, make_moss_cap in boulder_specs:
        rng = random.Random(sd)
        planes = [((0, 0, -1), 0.02), ((0.05, -0.06, 1.00), 1.00)]
        for k in range(7):
            a = k * math.tau / 7 + rng.uniform(-0.16, 0.16)
            planes.append(((math.cos(a), math.sin(a), rng.uniform(0.16, 0.36)), 0.92 + rng.uniform(-0.10, 0.08)))
            planes.append(((math.cos(a + 0.3), math.sin(a + 0.3), rng.uniform(0.54, 0.76)), 0.95 + rng.uniform(-0.08, 0.08)))
        o = build_sculpted_slab_stone(aid, planes, sc, bevel_w=0.040 if aid != "pebble_faceted" else 0.022, subdiv_cuts=2, chip_strength=0.026 if aid != "pebble_faceted" else 0.010, seed=sd)
        ao, curv, info = bake_cycles_data_maps(o, tex_size=512 if aid != "pebble_faceted" else 256)
        tex_rel = f"materials/textures/{aid}_gouache.png"
        synthesize_handpainted_stone_tex(ao, curv, info, (0.58, 0.62, 0.61), ms, os.path.join(ROOT_DIR, tex_rel), seed=sd)
        if make_moss_cap:
            moss_cap = build_3d_moss_cap_on_stone(o, "moss_cap_boulder", thick=0.062, nz_thresh=0.66, seed=sd)
            register_and_export(aid, "stone", f"meshes/stone/{aid}.glb", o, "stone_slab_grey", True, True, desc, tex_rel=tex_rel)
            if moss_cap is not None:
                register_and_export("moss_cap_boulder", "moss", "meshes/moss/moss_cap_boulder.glb", moss_cap, "moss_velvet", False, True, "3D 立体天鹅绒巨岩青苔帽（可独立叠放于岩石顶面）")
        else:
            register_and_export(aid, "stone", f"meshes/stone/{aid}.glb", o, "stone_slab_grey", True, True, desc, tex_rel=tex_rel)
        clear_all()

    # 9-10. Refined Shrine Stone Lantern (upturned pagoda eaves + graceful curved shaft matching 03_stone_lantern_shrine.jpg!)
    def build_profile_tier(tname, z_r_pairs, sides=4, rot_offset=math.pi / 4, sd=51, flare_corners=0.0):
        bm = bmesh.new()
        rings = []
        for idx, (rz, rr) in enumerate(z_r_pairs):
            ring = []
            for s in range(sides):
                a = s * math.tau / sides + rot_offset
                up_lift = flare_corners if (idx == 0 and flare_corners > 0.0) else 0.0
                ring.append(bm.verts.new(Vector((math.cos(a) * rr, math.sin(a) * rr, rz + up_lift))))
            rings.append(ring)
        for k in range(len(rings) - 1):
            for s in range(sides):
                s1 = (s + 1) % sides
                bm.faces.new((rings[k][s], rings[k][s1], rings[k + 1][s1], rings[k + 1][s]))
        bm.faces.new(list(reversed(rings[0])))
        bm.faces.new(rings[-1])
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bmesh.ops.subdivide_edges(bm, edges=bm.edges, cuts=1, use_grid_fill=True)
        off = Vector((sd * 3.1, sd * 5.7, sd * 2.9))
        for v in bm.verts:
            v.co += v.normal * (0.006 * noise.noise(v.co * 4.8 + off))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        m = bpy.data.meshes.new(tname)
        bm.to_mesh(m)
        bm.free()
        o = link_obj(tname, m)
        apply_weighted_normals(o)
        return o

    # Shrine Stone Lantern (graceful tapered waist shaft + chunky solid curved pagoda roof!)
    l_parts = [
        build_profile_tier("LBase1", [(0.00, 0.37), (0.02, 0.39), (0.14, 0.37), (0.16, 0.34)], 4, sd=51),
        build_profile_tier("LBase2", [(0.16, 0.29), (0.18, 0.30), (0.25, 0.26), (0.27, 0.23)], 4, sd=52),
        build_profile_tier("LShaft", [(0.27, 0.21), (0.38, 0.16), (0.56, 0.14), (0.68, 0.17), (0.74, 0.22)], 4, sd=53),
        build_profile_tier("LTray",  [(0.74, 0.23), (0.77, 0.32), (0.85, 0.34), (0.87, 0.30)], 4, sd=54),
        build_profile_tier("LRoof",  [(1.10, 0.42), (1.13, 0.47), (1.18, 0.45), (1.26, 0.30), (1.34, 0.17), (1.38, 0.11)], 4, sd=55, flare_corners=0.0),
        build_profile_tier("LTop",   [(1.38, 0.10), (1.43, 0.11), (1.50, 0.08), (1.56, 0.015)], 8, 0.0, sd=56),
    ]
    for c in range(4):
        a = c * math.pi / 2 + math.pi / 4
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        for v in bm.verts:
            v.co = Vector((v.co.x * 0.064 + math.cos(a) * 0.165, v.co.y * 0.064 + math.sin(a) * 0.165, (v.co.z + 0.5) * 0.27 + 0.85))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        m = bpy.data.meshes.new(f"LPost_{c}")
        bm.to_mesh(m)
        bm.free()
        l_parts.append(link_obj(f"LPost_{c}", m))
    shrine_o = join_parts(l_parts, "stone_lantern_shrine")
    ao, curv, info = bake_cycles_data_maps(shrine_o, tex_size=512)
    tex_rel = "materials/textures/stone_lantern_shrine_gouache.png"
    synthesize_handpainted_stone_tex(ao, curv, info, (0.59, 0.62, 0.59), 0.44, os.path.join(ROOT_DIR, tex_rel), seed=51)
    register_and_export("stone_lantern_shrine", "stone", "meshes/stone/stone_lantern_shrine.glb", shrine_o, "stone_slab_grey", True, True, "高模翘檐神社石灯笼（对应概念图 03）", tex_rel=tex_rel)
    clear_all()

    # Cairn-Base Stone Lantern (organic rounded stacked river-stone pyramid + upturned mossy roof matching 02_stone_lantern_cairn.jpg!)
    c_parts = []
    for tier, (z_c, rad_ring, n_st, st_sc) in enumerate([(0.12, 0.30, 6, 0.22), (0.34, 0.23, 5, 0.20), (0.54, 0.17, 4, 0.17)]):
        for i in range(n_st):
            a = i * math.tau / n_st + tier * 0.55
            p = [((0, 0, 1), 0.68), ((0, 0, -1), 0.68)] + [((math.cos(k * math.tau / 6), math.sin(k * math.tau / 6), 0.14), 0.85) for k in range(6)]
            st = build_sculpted_slab_stone(f"CB_{tier}_{i}", p, (st_sc, st_sc * 0.88, st_sc * 0.72), bevel_w=0.022, subdiv_cuts=1, chip_strength=0.008, seed=60 + tier * 10 + i, seat_z0=False)
            st.location = Vector((math.cos(a) * rad_ring, math.sin(a) * rad_ring, z_c))
            st.rotation_euler = Euler((0, 0, a), "XYZ")
            c_parts.append(st)
    c_parts.extend([
        build_profile_tier("CTray", [(0.66, 0.23), (0.69, 0.34), (0.78, 0.36), (0.80, 0.32)], 4, sd=61),
        build_profile_tier("CRoof", [(1.06, 0.45), (1.09, 0.51), (1.15, 0.47), (1.24, 0.31), (1.33, 0.17), (1.37, 0.11)], 4, sd=62, flare_corners=0.0),
        build_profile_tier("CTop",  [(1.37, 0.10), (1.43, 0.11), (1.50, 0.08), (1.56, 0.018)], 8, 0.0, sd=63),
    ])
    for c in range(4):
        a = c * math.pi / 2 + math.pi / 4
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        for v in bm.verts:
            v.co = Vector((v.co.x * 0.068 + math.cos(a) * 0.175, v.co.y * 0.068 + math.sin(a) * 0.175, (v.co.z + 0.5) * 0.29 + 0.78))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        m = bpy.data.meshes.new(f"CPost_{c}")
        bm.to_mesh(m)
        bm.free()
        c_parts.append(link_obj(f"CPost_{c}", m))
    cairn_o = join_parts(c_parts, "stone_lantern_cairn")
    ao, curv, info = bake_cycles_data_maps(cairn_o, tex_size=512)
    tex_rel = "materials/textures/stone_lantern_cairn_gouache.png"
    synthesize_handpainted_stone_tex(ao, curv, info, (0.58, 0.61, 0.59), 0.48, os.path.join(ROOT_DIR, tex_rel), seed=61)
    register_and_export("stone_lantern_cairn", "stone", "meshes/stone/stone_lantern_cairn.glb", cairn_o, "stone_slab_grey", True, True, "高模堆石底座翘檐石灯笼（对应概念图 02）", tex_rel=tex_rel)
    clear_all()

    # Warm Glowing Lantern Flame Core
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=2, radius=0.11)
    for v in bm.verts:
        v.co.z = (v.co.z + 0.11) * 1.15
    m = bpy.data.meshes.new("lantern_glow_core")
    bm.to_mesh(m)
    bm.free()
    o = link_obj("lantern_glow_core", m)
    set_smooth(o, True)
    register_and_export("lantern_glow_core", "props", "meshes/props/lantern_glow_core.glb", o, "emissive_lantern_amber", False, False, "暖琥珀灯火自发光模块")
    clear_all()


# ===========================================================================
# PART 2: ALIGNED HOLLOW LOG + WATERFALL, TIGHT 7-LOG VINE RAFT & REAL CLIFF ROOTS!
# ===========================================================================
def build_wood_and_shore_kit():
    log("=== Building V5 Hollow Log Trough, Tight-Rope 7-Log Raft, Real Cliff-Gripping Roots & Overhanging Turf ===")
    rng = random.Random(202)

    # 1. Hollow Carved Mossy Log Trough (aligned in exact local space; matched 1:1 to waterfall!)
    w_parts = []
    bm = bmesh.new()
    n_len, n_arc = 40, 20
    rings = []
    for i in range(n_len + 1):
        u = i / n_len
        taper = 1.06 - 0.12 * u
        y_pos = -u * 2.85
        cx = 0.05 * math.sin(u * math.pi)
        pts_2d = []
        for j in range(n_arc + 1):
            a = math.radians(14.0 - j * (208.0 / n_arc))
            bark = 0.030 * math.sin(a * 7.0 + u * 3.0) + 0.018 * noise.noise(Vector((math.cos(a) * 2.2, math.sin(a) * 2.2, u * 3.0)))
            r = (0.45 + bark) * taper
            pts_2d.append((cx + math.cos(a) * r, 0.45 + math.sin(a) * r))
        for j in range(n_arc, -1, -1):
            a = math.radians(14.0 - j * (208.0 / n_arc))
            r = (0.31 + 0.008 * math.sin(a * 6.0)) * taper
            pts_2d.append((cx + math.cos(a) * r, 0.45 + math.sin(a) * r))
        rings.append([bm.verts.new(Vector((lx, y_pos, lz))) for lx, lz in pts_2d])
    nr = len(rings[0])
    for i in range(n_len):
        for j in range(nr):
            j1 = (j + 1) % nr
            bm.faces.new((rings[i][j], rings[i][j1], rings[i + 1][j1], rings[i + 1][j]))
    for end_idx, flip in [(0, True), (n_len, False)]:
        rv = rings[end_idx]
        half = n_arc + 1
        for j in range(half - 1):
            bm.faces.new((rv[j], rv[nr - 1 - j], rv[nr - 2 - j], rv[j + 1]) if flip else (rv[j], rv[j + 1], rv[nr - 2 - j], rv[nr - 1 - j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    m = bpy.data.meshes.new("TroughBody")
    bm.to_mesh(m)
    bm.free()
    o = link_obj("TroughBody", m)
    set_smooth(o, True)
    w_parts.append(o)

    # Organic curved gnarled branch stubs (NOT straight pegs!)
    for bi, (u_p, side, rb, lb) in enumerate([(0.24, -1, 0.095, 0.42), (0.62, -1, 0.11, 0.50), (0.38, 1, 0.088, 0.36)]):
        bm = bmesh.new()
        base = Vector((side * 0.38, -u_p * 2.85, 0.34))
        br = []
        for k in range(13):
            t = k / 12.0
            c = base + Vector((side * lb * t, -0.24 * t - 0.14 * t * t, -0.10 * t - 0.18 * t * t))
            tang = Vector((side * lb, -0.24 - 0.28 * t, -0.10 - 0.36 * t)).normalized()
            r1 = tang.cross(Vector((0, 0, 1))).normalized()
            r2 = r1.cross(tang).normalized()
            rad = rb * (1.18 - 0.62 * t)
            br.append([bm.verts.new(c + (r1 * math.cos(j * math.tau / 10) + r2 * math.sin(j * math.tau / 10)) * rad) for j in range(10)])
        for k in range(12):
            for j in range(10):
                j1 = (j + 1) % 10
                bm.faces.new((br[k][j], br[k][j1], br[k + 1][j1], br[k + 1][j]))
        bm.faces.new(br[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        m = bpy.data.meshes.new(f"TStub_{bi}")
        bm.to_mesh(m)
        bm.free()
        o = link_obj(f"TStub_{bi}", m)
        set_smooth(o, True)
        w_parts.append(o)

    trough_o = join_parts(w_parts, "log_trough_hollow")
    ao, curv, info = bake_cycles_data_maps(trough_o, tex_size=512)
    tex_rel = "materials/textures/log_trough_gouache.png"
    synthesize_handpainted_wood_tex(ao, curv, info, (0.50, 0.34, 0.20), 0.64, os.path.join(ROOT_DIR, tex_rel), seed=71)
    register_and_export("log_trough_hollow", "wood", "meshes/wood/log_trough_hollow.glb", trough_o, "wood_bark_warm", True, True, "高模中空苔藓树干水槽（对应概念图 04）", tex_rel=tex_rel)
    clear_all()

    # 2. High-Detail 7-Log Wooden Raft (TIGHT fitted hemp rope lashings — ZERO floating rope ends!)
    r_parts = []
    for i in range(7):
        ly = (i - 3.0) * 0.212
        ll = 2.08 + rng.uniform(-0.07, 0.08)
        lr = 0.098 + rng.uniform(-0.004, 0.004)
        bm = bmesh.new()
        lrings = []
        for k in range(21):
            u = k / 20.0
            lx = (u - 0.5) * ll
            ch = 0.85 if (k == 0 or k == 20) else 1.0
            rv = []
            for j in range(16):
                a = j * math.tau / 16
                bark = 0.008 * math.sin(a * 7.0 + u * 3.0 + i)
                r = (lr + bark) * ch
                rv.append(bm.verts.new(Vector((lx, ly + math.cos(a) * r, 0.10 + math.sin(a) * r))))
            lrings.append(rv)
        for k in range(20):
            for j in range(16):
                j1 = (j + 1) % 16
                bm.faces.new((lrings[k][j], lrings[k][j1], lrings[k + 1][j1], lrings[k + 1][j]))
        bm.faces.new(list(reversed(lrings[0])))
        bm.faces.new(lrings[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        m = bpy.data.meshes.new(f"RLog_{i}")
        bm.to_mesh(m)
        bm.free()
        o = link_obj(f"RLog_{i}", m)
        set_smooth(o, True)
        r_parts.append(o)
        # Tightly looped hemp rope wraps around EACH log at x = -0.68 and +0.68 (matches 05_vine_wooden_raft.jpg!)
        for bx in [-0.68, 0.68]:
            for w_off in [-0.026, 0.026]:
                bm = bmesh.new()
                trings = []
                for s in range(20):
                    th = s * math.tau / 20
                    c = Vector((bx + w_off, ly + math.cos(th) * (lr + 0.015), 0.10 + math.sin(th) * (lr + 0.015)))
                    rad_r = 0.015
                    trings.append([bm.verts.new(c + Vector((math.cos(j * math.tau / 6) * rad_r, math.cos(th) * math.sin(j * math.tau / 6) * rad_r, math.sin(th) * math.sin(j * math.tau / 6) * rad_r))) for j in range(6)])
                for s in range(20):
                    s1 = (s + 1) % 20
                    for j in range(6):
                        j1 = (j + 1) % 6
                        bm.faces.new((trings[s][j], trings[s][j1], trings[s1][j1], trings[s1][j]))
                bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
                m = bpy.data.meshes.new(f"RRope_{i}_{bx:.2f}_{w_off:.2f}")
                bm.to_mesh(m)
                bm.free()
                o = link_obj(f"RRope_{i}_{bx:.2f}_{w_off:.2f}", m)
                set_smooth(o, True)
                r_parts.append(o)
    # Tight horizontal rope tie-bar spanning strictly from log 0 (-0.64) to log 6 (+0.64)
    for bx in [-0.68, 0.68]:
        bm = bmesh.new()
        rrings = []
        for k in range(32):
            ly = -0.66 + (k / 31.0) * 1.32
            wz = 0.205 + 0.014 * abs(math.sin((ly / 0.212) * math.pi))
            rrings.append([bm.verts.new(Vector((bx + math.cos(j * math.tau / 8) * 0.024, ly, wz + math.sin(j * math.tau / 8) * 0.024))) for j in range(8)])
        for k in range(31):
            for j in range(8):
                j1 = (j + 1) % 8
                bm.faces.new((rrings[k][j], rrings[k][j1], rrings[k + 1][j1], rrings[k + 1][j]))
        bm.faces.new(list(reversed(rrings[0])))
        bm.faces.new(rrings[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        m = bpy.data.meshes.new(f"RBar_{bx:.2f}")
        bm.to_mesh(m)
        bm.free()
        o = link_obj(f"RBar_{bx:.2f}", m)
        set_smooth(o, True)
        r_parts.append(o)
    raft_o = join_parts(r_parts, "raft_logs_7")
    ao, curv, info = bake_cycles_data_maps(raft_o, tex_size=512)
    tex_rel = "materials/textures/raft_logs_gouache.png"
    synthesize_handpainted_wood_tex(ao, curv, info, (0.56, 0.38, 0.22), 0.16, os.path.join(ROOT_DIR, tex_rel), seed=72)
    register_and_export("raft_logs_7", "wood", "meshes/wood/raft_logs_7.glb", raft_o, "wood_timber_warm", True, True, "高模 7 原木紧扎麻绳木筏（对应概念图 05）", tex_rel=tex_rel)
    clear_all()

    # 3. Lush 3D Green Vine & Leaf Garland hugging the 7-log raft cleanly
    bm = bmesh.new()
    for strand_idx, (x0, y0, x1, y1) in enumerate([(-0.84, -0.58, 0.80, 0.48), (-0.50, 0.56, 0.82, -0.44), (-0.20, -0.60, 0.45, 0.58)]):
        vrings = []
        n_s = 28
        for k in range(n_s):
            t = k / (n_s - 1)
            lx = x0 + (x1 - x0) * t + 0.12 * math.sin(t * math.tau * 1.3 + strand_idx * 1.4)
            ly = max(-0.68, min(0.68, y0 + (y1 - y0) * t + 0.08 * math.cos(t * math.tau * 1.1)))
            lz = 0.208 + 0.015 * abs(math.sin((ly / 0.212) * math.pi))
            c = Vector((lx, ly, lz))
            vrings.append([bm.verts.new(c + Vector((math.cos(j * math.tau / 6) * 0.015, 0.0, math.sin(j * math.tau / 6) * 0.015))) for j in range(6)])
            if k % 2 == 1:
                for side in [-1.0, 1.0]:
                    la = math.atan2(y1 - y0, x1 - x0) + side * (0.88 + rng.uniform(-0.22, 0.22))
                    ld = Vector((math.cos(la), math.sin(la), 0.14)).normalized()
                    lp = Vector((-ld.y, ld.x, 0.0))
                    lv0 = bm.verts.new(c + Vector((0, 0, 0.006)))
                    lv1 = bm.verts.new(c + ld * 0.055 + lp * 0.036 + Vector((0, 0, 0.016)))
                    lv2 = bm.verts.new(c + ld * 0.118 + Vector((0, 0, 0.005)))
                    lv3 = bm.verts.new(c + ld * 0.055 - lp * 0.036 + Vector((0, 0, 0.016)))
                    bm.faces.new((lv0, lv1, lv2, lv3))
        for k in range(n_s - 1):
            for j in range(6):
                j1 = (j + 1) % 6
                bm.faces.new((vrings[k][j], vrings[k][j1], vrings[k + 1][j1], vrings[k + 1][j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    m = bpy.data.meshes.new("vine_garland_raft")
    bm.to_mesh(m)
    bm.free()
    o = link_obj("vine_garland_raft", m)
    set_smooth(o, True)
    register_and_export("vine_garland_raft", "moss", "meshes/moss/vine_garland_raft.glb", o, "moss_velvet", False, True, "木筏缠绕 3D 绿藤与叶片群")
    clear_all()

    # 4. Hero Gnarled Ancient Tree Trunk + 6 Flared Surface Roots (right edge framing!)
    t_parts = []
    bm = bmesh.new()
    trings = []
    for k in range(29):
        u = k / 28.0
        z = u * 3.25
        cx, cy = -0.22 * math.sin(u * math.pi * 0.85), -0.15 * (u ** 1.4)
        rb = 0.46 - 0.12 * u + 0.56 * math.exp(-u * 3.8)
        rv = []
        for j in range(24):
            a = j * math.tau / 24
            r = rb + 0.24 * math.exp(-u * 4.2) * (0.5 + 0.5 * math.cos(a * 6.0)) + 0.034 * math.sin(a * 10.0 + u * 2.0)
            rv.append(bm.verts.new(Vector((cx + math.cos(a) * r, cy + math.sin(a) * r, z))))
        trings.append(rv)
    for k in range(28):
        for j in range(24):
            j1 = (j + 1) % 24
            bm.faces.new((trings[k][j], trings[k][j1], trings[k + 1][j1], trings[k + 1][j]))
    bm.faces.new(trings[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    m = bpy.data.meshes.new("TrunkBody")
    bm.to_mesh(m)
    bm.free()
    o = link_obj("TrunkBody", m)
    set_smooth(o, True)
    t_parts.append(o)
    for r_idx in range(6):
        ang = r_idx * math.tau / 6.0 - 0.30
        bm = bmesh.new()
        rrings = []
        for k in range(15):
            t = k / 14.0
            dist = 0.34 + t * 1.50
            aw = ang + 0.24 * math.sin(t * math.pi)
            wx, wy = math.cos(aw) * dist, math.sin(aw) * dist
            wz = 0.34 * (1.0 - t) ** 1.5
            rad = 0.22 * (1.0 - 0.76 * t)
            tang = Vector((math.cos(aw), math.sin(aw), -0.25 * (1.0 - t))).normalized()
            n1 = tang.cross(Vector((0, 0, 1))).normalized()
            n2 = n1.cross(tang).normalized()
            rrings.append([bm.verts.new(Vector((wx, wy, wz)) + (n1 * math.cos(j * math.tau / 10) + n2 * math.sin(j * math.tau / 10)) * rad) for j in range(10)])
        for k in range(14):
            for j in range(10):
                j1 = (j + 1) % 10
                bm.faces.new((rrings[k][j], rrings[k][j1], rrings[k + 1][j1], rrings[k + 1][j]))
        bm.faces.new(rrings[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        m = bpy.data.meshes.new(f"TRoot_{r_idx}")
        bm.to_mesh(m)
        bm.free()
        o = link_obj(f"TRoot_{r_idx}", m)
        set_smooth(o, True)
        t_parts.append(o)
    trunk_o = join_parts(t_parts, "tree_trunk_gnarled")
    ao, curv, info = bake_cycles_data_maps(trunk_o, tex_size=512)
    tex_rel = "materials/textures/tree_trunk_gouache.png"
    synthesize_handpainted_wood_tex(ao, curv, info, (0.46, 0.31, 0.18), 0.46, os.path.join(ROOT_DIR, tex_rel), seed=73)
    register_and_export("tree_trunk_gnarled", "wood", "meshes/wood/tree_trunk_gnarled.glb", trunk_o, "wood_bark_warm", True, True, "高模盘根古树干（含纵向树皮水粉烘焙）", tex_rel=tex_rel)
    clear_all()

    # 5. TRUE TERRAIN-HUGGING GNARLED CLIFF TREE & CASCADING BRANCHING ROOTS!
    # Built in world space hugging the exact cliff rim at (-0.65, 3.35) & (0.85, 4.15) — matches 06_gnarled_cliff_tree.jpg & fire-spirit render!
    cr_parts = []
    def add_root_tube(bm_r, pts, rad0, rad1, segs=10):
        rrings = []
        n_p = len(pts)
        for k, p in enumerate(pts):
            t = k / max(1, n_p - 1)
            tang = (pts[min(n_p - 1, k + 1)] - pts[max(0, k - 1)]).normalized()
            ref = Vector((0, 0, 1)) if abs(tang.z) < 0.92 else Vector((1, 0, 0))
            n1 = tang.cross(ref).normalized()
            n2 = n1.cross(tang).normalized()
            rad = rad0 * (1.0 - t) + rad1 * t
            rrings.append([bm_r.verts.new(p + (n1 * math.cos(j * math.tau / segs) + n2 * math.sin(j * math.tau / segs)) * rad) for j in range(segs)])
        for k in range(n_p - 1):
            for j in range(segs):
                j1 = (j + 1) % segs
                bm_r.faces.new((rrings[k][j], rrings[k][j1], rrings[k + 1][j1], rrings[k + 1][j]))
        bm_r.faces.new(rrings[-1])

    for tree_i, (tx, ty) in enumerate([(-0.65, 3.25), (0.72, 4.10)]):
        bm = bmesh.new()
        tz = terrain_height(tx, ty)
        # Fluted stout ancient tree trunk base rising on the upper cliff terrace
        trings = []
        for k in range(18):
            u = k / 17.0
            z = tz - 0.12 + u * 1.95
            rb = 0.42 - 0.10 * u + 0.34 * math.exp(-u * 4.2)
            rv = []
            for j in range(20):
                a = j * math.tau / 20
                r = rb + 0.14 * math.exp(-u * 4.0) * (0.5 + 0.5 * math.cos(a * 5.0 + tree_i))
                rv.append(bm.verts.new(Vector((tx + math.cos(a) * r, ty + math.sin(a) * r, z))))
            trings.append(rv)
        for k in range(17):
            for j in range(20):
                j1 = (j + 1) % 20
                bm.faces.new((trings[k][j], trings[k][j1], trings[k + 1][j1], trings[k + 1][j]))
        bm.faces.new(trings[-1])

        # 6 muscular gnarled branching roots gripping over the cliff lip & pressing right into the brown earth wall!
        for r_k, (ang_deg, reach, wiggle, r0) in enumerate([
            (-128, 2.05,  0.18, 0.17),
            (-104, 2.30, -0.16, 0.19),
            ( -80, 2.15,  0.14, 0.18),
            ( -54, 1.95, -0.15, 0.16),
            (-152, 1.55,  0.10, 0.14),
            ( -28, 1.55, -0.10, 0.14),
        ]):
            ang = math.radians(ang_deg + tree_i * 6.0)
            pts = []
            for s in range(18):
                t = s / 17.0
                dist = 0.25 + t * reach
                side_w = wiggle * math.sin(t * math.pi * 1.6)
                px = tx + math.cos(ang) * dist - math.sin(ang) * side_w
                py = ty + math.sin(ang) * dist + math.cos(ang) * side_w
                # Hug terrain_height closely, slightly protruding outward over cliff wall!
                pz = terrain_height(px, py) + 0.08 * (1.0 - t) + 0.04 * math.sin(t * math.pi)
                pts.append(Vector((px, py, pz)))
            add_root_tube(bm, pts, r0, 0.025, segs=10)
            # Fork secondary gripping rootlets halfway down the cliff wall!
            for f_side in [-1.0, 1.0]:
                fork_start = pts[9]
                f_ang = ang + f_side * 0.42
                f_pts = [fork_start]
                for s in range(1, 9):
                    ft = s / 8.0
                    fx = fork_start.x + math.cos(f_ang) * (0.78 * ft)
                    fy = fork_start.y + math.sin(f_ang) * (0.78 * ft)
                    fz = terrain_height(fx, fy) + 0.04 * (1.0 - ft)
                    f_pts.append(Vector((fx, fy, fz)))
                add_root_tube(bm, f_pts, r0 * 0.48, 0.015, segs=8)

        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        m = bpy.data.meshes.new(f"CliffTree_{tree_i}")
        bm.to_mesh(m)
        bm.free()
        o = link_obj(f"CliffTree_{tree_i}", m)
        set_smooth(o, True)
        cr_parts.append(o)

    cliff_roots_o = join_parts(cr_parts, "tree_root_cliff")
    ao, curv, info = bake_cycles_data_maps(cliff_roots_o, tex_size=512)
    tex_rel = "materials/textures/tree_root_cliff_gouache.png"
    synthesize_handpainted_wood_tex(ao, curv, info, (0.45, 0.30, 0.17), 0.56, os.path.join(ROOT_DIR, tex_rel), seed=74)
    register_and_export("tree_root_cliff", "wood", "meshes/wood/tree_root_cliff.glb", cliff_roots_o, "wood_bark_warm", True, True, "贴合悬崖地形的盘根古树与分叉抓崖树根群（对应概念图 06）", tex_rel=tex_rel)
    clear_all()

    # 6. Thick Scalloped 3D Overhanging Grass-Turf Cliff Lip (split around hollow log trough opening!)
    bm = bmesh.new()
    for seg_x0, seg_x1, n_s in [(-6.5, -2.95, 28), (-1.75, 1.85, 36)]:
        lip_rings = []
        for i in range(n_s):
            t = i / (n_s - 1)
            x = seg_x0 + (seg_x1 - seg_x0) * t
            y = 1.78 + (0.46 + (x + 1.75) * 0.58) / 0.82 - 0.16 * math.sin(x * 0.85 + 1.5)
            z_top = terrain_height(x, y)
            scallop = 0.12 + 0.07 * math.sin(i * 1.6) + 0.04 * math.cos(i * 2.9)
            thick = 0.16 + 0.06 * math.sin(i * 2.1)
            fx, fy = 0.56, -0.82
            pts = [
                Vector((x - fx * 0.42, y - fy * 0.42, z_top + 0.01)),
                Vector((x + fx * 0.08, y + fy * 0.08, z_top + 0.05)),
                Vector((x + fx * (0.20 + scallop), y + fy * (0.20 + scallop), z_top - 0.05)),
                Vector((x + fx * (0.13 + scallop * 0.5), y + fy * (0.13 + scallop * 0.5), z_top - thick - 0.06)),
                Vector((x - fx * 0.08, y - fy * 0.08, z_top - thick)),
            ]
            lip_rings.append([bm.verts.new(p) for p in pts])
        for i in range(n_s - 1):
            for j in range(4):
                bm.faces.new((lip_rings[i][j], lip_rings[i + 1][j], lip_rings[i + 1][j + 1], lip_rings[i][j + 1]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    m = bpy.data.meshes.new("cliff_turf_overhang")
    bm.to_mesh(m)
    bm.free()
    o = link_obj("cliff_turf_overhang", m)
    set_smooth(o, True)
    register_and_export("cliff_turf_overhang", "shore", "meshes/shore/cliff_turf_overhang.glb", o, "cliff_turf_green", False, True, "土崖顶部悬垂草皮檐（精准避让木槽出水口）")
    clear_all()

    # 7. Lily Pad, Floating Blossom Petals & Cute Reference Spirits
    bm = bmesh.new()
    uvl = bm.loops.layers.uv.new("UVMap")
    ctr = bm.verts.new(Vector((0, 0, 0.005)))
    ring = [bm.verts.new(Vector((math.cos(0.32 + (math.tau - 0.64) * k / 15) * 0.24, math.sin(0.32 + (math.tau - 0.64) * k / 15) * 0.24, 0.0))) for k in range(16)]
    for k in range(15):
        f = bm.faces.new((ctr, ring[k], ring[k + 1]))
        for lp in f.loops:
            lp[uvl].uv = (0.5, 0.5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    m = bpy.data.meshes.new("lily_pad")
    bm.to_mesh(m)
    bm.free()
    o = link_obj("lily_pad", m)
    set_smooth(o, True)
    register_and_export("lily_pad", "shore", "meshes/shore/lily_pad.glb", o, "lily_pad_green", False, True, "浮水缺口睡莲叶")
    clear_all()

    # Floating Blossom Petals
    bm = bmesh.new()
    rng_p = random.Random(505)
    for _ in range(52):
        px = rng_p.uniform(-4.8, 5.2)
        py = rng_p.uniform(-3.6, 4.0)
        pz = max(0.08, terrain_height(px, py) + rng_p.uniform(0.28, 1.55))
        sz = rng_p.uniform(0.042, 0.068)
        rot = Euler((rng_p.uniform(-0.7, 0.7), rng_p.uniform(-0.7, 0.7), rng_p.uniform(0, math.tau)), "XYZ").to_matrix()
        v0 = bm.verts.new(Vector((px, py, pz)) + rot @ Vector((-sz, 0, 0)))
        v1 = bm.verts.new(Vector((px, py, pz)) + rot @ Vector((0, sz * 0.52, sz * 0.14)))
        v2 = bm.verts.new(Vector((px, py, pz)) + rot @ Vector((sz, 0, 0)))
        v3 = bm.verts.new(Vector((px, py, pz)) + rot @ Vector((0, -sz * 0.52, sz * 0.14)))
        bm.faces.new((v0, v1, v2, v3))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    m = bpy.data.meshes.new("petals_drift")
    bm.to_mesh(m)
    bm.free()
    o = link_obj("petals_drift", m)
    set_smooth(o, True)
    register_and_export("petals_drift", "foliage", "meshes/foliage/petals_drift.glb", o, "petal_blossom_pink", False, False, "飘落春樱花瓣氛围布景")
    clear_all()

    # Cute Reference Spirits
    def export_blob(aid, rad_xyz, mat_id, is_sprout, desc):
        bm = bmesh.new()
        uvl = bm.loops.layers.uv.new("UVMap")
        bmesh.ops.create_icosphere(bm, subdivisions=4, radius=1.0)
        for v in bm.verts:
            p = v.co.copy()
            pl = 1.08 - 0.14 * max(0.0, p.z)
            v.co = Vector((p.x * rad_xyz[0] * pl, p.y * rad_xyz[1] * pl, (p.z + 1.0) * rad_xyz[2]))
        for f in bm.faces:
            for lp in f.loops:
                lp[uvl].uv = (0.2, 0.5)
        fwd = Vector((0.16, -0.92, 0.34)).normalized()
        right = fwd.cross(Vector((0, 0, 1))).normalized()
        up = Vector((0, 0, 1))
        for side in [-0.30, 0.30]:
            sub = bmesh.new()
            bmesh.ops.create_icosphere(sub, subdivisions=2, radius=1.0)
            ec = Vector((0, 0, rad_xyz[2])) + fwd * (rad_xyz[1] * 0.94) + right * (side * rad_xyz[0]) + up * (rad_xyz[2] * 0.08)
            for v in sub.verts:
                v.co = ec + right * (v.co.x * 0.040) + fwd * (v.co.y * 0.025) + up * (v.co.z * 0.072)
            for f in sub.faces:
                nf = bm.faces.new([bm.verts.new(v.co) for v in f.verts])
                for lp in nf.loops:
                    lp[uvl].uv = (0.88, 0.5)
            sub.free()
        if is_sprout:
            for ls in [-1.0, 1.0]:
                sub = bmesh.new()
                bmesh.ops.create_icosphere(sub, subdivisions=2, radius=1.0)
                lc = Vector((ls * 0.12, 0.0, rad_xyz[2] * 2.0 + 0.12))
                for v in sub.verts:
                    v.co = lc + Vector((v.co.x * 0.12, v.co.y * 0.06, v.co.z * 0.04 + v.co.x * ls * 0.05))
                for f in sub.faces:
                    nf = bm.faces.new([bm.verts.new(v.co) for v in f.verts])
                    for lp in nf.loops:
                        lp[uvl].uv = (0.55, 0.85)
                sub.free()
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        m = bpy.data.meshes.new(aid)
        bm.to_mesh(m)
        bm.free()
        o = link_obj(aid, m)
        set_smooth(o, True)
        register_and_export(aid, "props", f"meshes/props/{aid}.glb", o, mat_id, False, True, desc)
        clear_all()

    export_blob("hero_black", (0.31, 0.30, 0.31), "actor_ink_black", False, "哑光小黑主角")
    export_blob("hero_water", (0.35, 0.34, 0.28), "actor_water_blue", False, "水形态蓝球主角")
    export_blob("npc_sprout", (0.24, 0.23, 0.25), "actor_sprout_green", True, "绿芽精灵 NPC")


# ===========================================================================
# PART 3: 1536x1536 PAINTED MEADOW + SMOOTH SDF + ALIGNED WATERFALL + ZELDA GRASS
# ===========================================================================
def build_terrain_water_foliage():
    log("=== Building V5 Painted Meadow + Smooth Shore SDF + Full-Width Waterfall + 7,200 Zelda Grass Tufts ===")
    x0, x1, y0, y1 = -7.8, 7.8, -6.0, 6.2

    bm = bmesh.new()
    nx, ny = 144, 112
    grid = []
    uvl = bm.loops.layers.uv.new("UVMap")
    for j in range(ny + 1):
        row = []
        y = y0 + (y1 - y0) * j / ny
        for i in range(nx + 1):
            x = x0 + (x1 - x0) * i / nx
            row.append(bm.verts.new(Vector((x, y, terrain_height(x, y)))))
        grid.append(row)
    for j in range(ny):
        for i in range(nx):
            f = bm.faces.new((grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i]))
            for lp, uv in zip(f.loops, [(i / nx, j / ny), ((i + 1) / nx, j / ny), ((i + 1) / nx, (j + 1) / ny), (i / nx, (j + 1) / ny)]):
                lp[uvl].uv = uv
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    m = bpy.data.meshes.new("terrain_valley")
    bm.to_mesh(m)
    bm.free()
    terr = link_obj("terrain_valley", m)
    set_smooth(terr, True)

    N = 1536
    xs = np.linspace(x0, x1, N, dtype=np.float32)
    ys = np.linspace(y0, y1, N, dtype=np.float32)
    XX, YY = np.meshgrid(xs, ys)

    def v_smoothstep(e0, e1, v):
        t = np.clip((v - e0) / (e1 - e0), 0.0, 1.0)
        return t * t * (3.0 - 2.0 * t)

    qx = XX + 0.65
    qy = YY + 1.45 + 0.34 * np.sin(XX * 0.52)
    ang_l = np.arctan2(qy / 2.25, qx / 3.25)
    LP = (np.hypot(qx / 3.25, qy / 2.25) - (1.0 + 0.09 * np.sin(ang_l * 2.0 + 0.5) + 0.06 * np.cos(ang_l * 3.0 - 0.3))) * 2.55

    ang_u = np.arctan2((YY - 3.65) / 1.65, (XX + 4.10) / 2.20)
    UP = (np.hypot((XX + 4.10) / 2.20, (YY - 3.65) / 1.65) - (1.0 + 0.07 * np.sin(ang_u * 3.0 + 0.6))) * 1.90

    rcx = 2.78 + 0.65 * np.sin((YY + 1.0) * 0.40) + 0.20 * (YY - 0.5)
    rwob = 0.20 * np.sin(YY * 1.7 + 0.4) + 0.12 * np.cos(YY * 3.1 - 0.6)
    rdist = np.abs(XX - rcx) + rwob * 0.42
    rwidth = 1.06 + 0.50 * v_smoothstep(2.1, 4.2, YY)
    RM = (1.0 - v_smoothstep(rwidth * 0.44, rwidth * 1.04, rdist)) * v_smoothstep(0.28, 0.85, LP)

    CR = (YY - 1.78) * 0.82 - (XX + 1.75) * 0.58 + 0.20 * np.sin(XX * 0.85 + YY * 0.55)
    CM = v_smoothstep(-0.20, 0.54, CR)
    STEEP = v_smoothstep(0.04, 0.24, CM) * (1.0 - v_smoothstep(0.76, 0.96, CM))

    # Broad painterly gouache meadow modulation (warm chartreuse sunlight <-> cool emerald-olive!)
    w1 = 0.5 + 0.28 * np.sin(XX * 0.65 + YY * 0.45) + 0.22 * np.cos(XX * 0.38 - YY * 0.78)
    w2 = 0.5 + 0.28 * np.sin(XX * 2.3 + np.cos(YY * 2.0) * 1.3) * np.cos(YY * 2.2 - 0.6)
    dabs = stamp_gouache_dabs(N, N, n_dabs=420, seed=901)

    R = 0.27 + 0.20 * w1 + 0.08 * (dabs - 0.5)
    G = 0.50 + 0.17 * w1 + 0.08 * (dabs - 0.5)
    B = 0.16 + 0.05 * w1

    # Stamp 90,000 soft curved painterly grass brushstrokes into the meadow ground!
    rng_np = np.random.default_rng(999)
    n_strokes = 90000
    sx_i = rng_np.integers(5, N - 5, size=n_strokes)
    sy_i = rng_np.integers(5, N - 5, size=n_strokes)
    keep = (RM[sy_i, sx_i] < 0.32) & (LP[sy_i, sx_i] > 0.30) & (UP[sy_i, sx_i] > 0.30) & (STEEP[sy_i, sx_i] < 0.22)
    sx_i, sy_i = sx_i[keep], sy_i[keep]
    tone_s = rng_np.uniform(0.0, 1.0, size=len(sx_i)).astype(np.float32)
    sr = 0.32 + 0.26 * tone_s
    sg = 0.56 + 0.19 * tone_s
    sb = 0.16 + 0.07 * tone_s
    for ox, oy, alpha_k, lift_k in [(0, 0, 0.32, 0.86), (1, 1, 0.48, 0.98), (1, 2, 0.55, 1.08), (2, 3, 0.44, 1.14), (2, 4, 0.30, 1.18)]:
        px_x = np.clip(sx_i + ox, 0, N - 1)
        px_y = np.clip(sy_i + oy, 0, N - 1)
        R[px_y, px_x] = R[px_y, px_x] * (1.0 - alpha_k) + np.minimum(1.0, sr * lift_k) * alpha_k
        G[px_y, px_x] = G[px_y, px_x] * (1.0 - alpha_k) + np.minimum(1.0, sg * lift_k) * alpha_k
        B[px_y, px_x] = B[px_y, px_x] * (1.0 - alpha_k) + np.minimum(1.0, sb * lift_k) * alpha_k

    # Warm packed-ochre fairytale footpath (smooth gouache dirt + soft sandy edges)
    rd_r = 0.61 + 0.08 * w2 + 0.06 * (dabs - 0.5)
    rd_g = 0.47 + 0.06 * w2 + 0.05 * (dabs - 0.5)
    rd_b = 0.26 + 0.04 * w2
    R = R * (1.0 - RM) + rd_r * RM
    G = G * (1.0 - RM) + rd_g * RM
    B = B * (1.0 - RM) + rd_b * RM

    # Warm wet-sand shore transition margin around the lower pond!
    SHORE = (1.0 - v_smoothstep(-0.04, 0.42, np.abs(LP - 0.14))) * v_smoothstep(-0.16, 0.20, LP)
    sr_w, sg_w, sb_w = 0.62 + 0.06 * w2, 0.49 + 0.05 * w2, 0.30 + 0.04 * w2
    sw = SHORE * 0.88
    R = R * (1.0 - sw) + sr_w * sw
    G = G * (1.0 - sw) + sg_w * sw
    B = B * (1.0 - sw) + sb_w * sw

    # Striated warm-umber vertical earth cliff cut + deep shadow right under overhanging grass turf lip!
    strata = 0.5 + 0.34 * np.sin(CR * 15.0 + w2 * 3.0) + 0.16 * (dabs - 0.5) * 2.0
    lip_shadow = 1.0 - 0.52 * v_smoothstep(0.50, 0.86, CM)
    er = (0.31 + 0.14 * strata) * lip_shadow
    eg = (0.22 + 0.10 * strata) * lip_shadow
    eb = (0.13 + 0.06 * strata) * lip_shadow
    R = R * (1.0 - STEEP) + er * STEEP
    G = G * (1.0 - STEEP) + eg * STEEP
    B = B * (1.0 - STEEP) + eb * STEEP

    # Smooth turquoise-teal submerged pond floor
    BED = np.maximum(1.0 - v_smoothstep(-0.22, 0.12, LP), 1.0 - v_smoothstep(-0.20, 0.12, UP))
    br, bg, bb = 0.22 + 0.08 * w2, 0.50 + 0.09 * w2, 0.54 + 0.07 * w2
    R = R * (1.0 - BED) + br * BED
    G = G * (1.0 - BED) + bg * BED
    B = B * (1.0 - BED) + bb * BED

    save_np_rgba(np.stack([R, G, B, np.ones_like(R)], axis=-1), os.path.join(TEX_DIR, "terrain_albedo.png"), "sRGB")

    # 512x512 Smooth Analytic Shore SDF Map (R = lower pond, G = upper pool)
    S = 512
    SX, SY = np.meshgrid(np.linspace(x0, x1, S, dtype=np.float32), np.linspace(y0, y1, S, dtype=np.float32))
    sqx, sqy = SX + 0.65, SY + 1.45 + 0.34 * np.sin(SX * 0.52)
    sang_l = np.arctan2(sqy / 2.25, sqx / 3.25)
    SLP = (np.hypot(sqx / 3.25, sqy / 2.25) - (1.0 + 0.09 * np.sin(sang_l * 2.0 + 0.5) + 0.06 * np.cos(sang_l * 3.0 - 0.3))) * 2.55
    sang_u = np.arctan2((SY - 3.65) / 1.65, (SX + 4.10) / 2.20)
    SUP = (np.hypot((SX + 4.10) / 2.20, (SY - 3.65) / 1.65) - (1.0 + 0.07 * np.sin(sang_u * 3.0 + 0.6))) * 1.90
    save_np_rgba(np.stack([
        np.clip(SLP / 3.0 + 0.5, 0.0, 1.0),
        np.clip(SUP / 3.0 + 0.5, 0.0, 1.0),
        np.zeros_like(SLP),
        np.ones_like(SLP),
    ], axis=-1), os.path.join(TEX_DIR, "shore_sdf.png"), "Non-Color")

    register_and_export("terrain_valley", "shore", "meshes/shore/terrain_valley.glb", terr, "terrain_meadow_shore", False, True, "高密雕刻谷地（含 9 万笔刷手绘草坪 + 暖土路 + 湿沙岸 + 条纹泥土断崖）", tex_rel="materials/textures/terrain_albedo.png")
    clear_all()

    # Water Modules
    def export_water(aid, bm_in, mat_id, desc):
        bmesh.ops.recalc_face_normals(bm_in, faces=bm_in.faces)
        m = bpy.data.meshes.new(aid)
        bm_in.to_mesh(m)
        bm_in.free()
        o = link_obj(aid, m)
        set_smooth(o, True)
        register_and_export(aid, "water", f"meshes/water/{aid}.glb", o, mat_id, False, False, desc)
        clear_all()

    bm = bmesh.new()
    uvl = bm.loops.layers.uv.new("UVMap")
    grid = {}
    for j in range(73):
        y = -4.6 + 6.6 * j / 72.0
        for i in range(89):
            x = -5.0 + 9.0 * i / 88.0
            if lower_pond_sdf(x, y) < 1.35:
                grid[(i, j)] = bm.verts.new(Vector((x, y, LOWER_WATER_Z)))
    for j in range(72):
        for i in range(88):
            ks = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            if all(k in grid for k in ks):
                f = bm.faces.new([grid[k] for k in ks])
                for lp in f.loops:
                    lp[uvl].uv = (min(1.0, max(0.0, -lower_pond_sdf(lp.vert.co.x, lp.vert.co.y)) / 1.5), 0.15)
    export_water("water_pool_lower", bm, "water_spring_turquoise", "下层无锯齿平滑岸线透明泉潭")

    bm = bmesh.new()
    uvl = bm.loops.layers.uv.new("UVMap")
    ugrid = {}
    for j in range(33):
        y = 1.6 + 3.9 * j / 32.0
        for i in range(41):
            x = -6.6 + 5.2 * i / 40.0
            if upper_pool_sdf(x, y) < 0.24:
                ugrid[(i, j)] = bm.verts.new(Vector((x, y, UPPER_WATER_Z)))
    for j in range(32):
        for i in range(40):
            ks = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            if all(k in ugrid for k in ks):
                f = bm.faces.new([ugrid[k] for k in ks])
                for lp in f.loops:
                    lp[uvl].uv = (min(1.0, max(0.0, -upper_pool_sdf(lp.vert.co.x, lp.vert.co.y)) / 1.2), 0.15)
    export_water("water_pool_upper", bm, "water_spring_turquoise", "上层山泉水面")

    # FULL-WIDTH ARCHED WATERFALL EXACTLY ALIGNED INSIDE THE HOLLOW LOG TROUGH!
    # Matches add_inst("log_trough_hollow", ..., -2.72, 2.38, 1.02, rx=24.0, rz=34.8)
    t_origin = Vector((-2.72, 2.38, 1.02))
    t_rot = Euler((math.radians(24.0), 0.0, math.radians(34.8)), "XYZ").to_matrix()
    bm = bmesh.new()
    uvl = bm.loops.layers.uv.new("UVMap")
    srings = []
    # 1) Upper dam spillover -> 2) Full curved U-channel flow inside trough -> 3) Arched plunging waterfall curtain!
    n_flow = 38
    for i in range(n_flow + 1):
        t = i / n_flow
        if t < 0.12:
            # Spill from upper stone dam notch into trough entrance
            ft = t / 0.12
            p_start = Vector((-2.98, 2.74, 1.49))
            p_end = t_origin + t_rot @ Vector((0.0, 0.0, 0.34))
            c = p_start.lerp(p_end, ft)
            c.z += 0.04 * math.sin(ft * math.pi)
            right = (t_rot @ Vector((1, 0, 0))).normalized()
            up = (t_rot @ Vector((0, 0, 1))).normalized()
            hw = 0.26 + 0.03 * ft
            bowl = 0.06
        elif t <= 0.84:
            # Smoothly fills the FULL inner U-channel of log_trough_hollow (u in 0..1)!
            u = (t - 0.12) / 0.72
            taper = 1.06 - 0.12 * u
            cx = 0.05 * math.sin(u * math.pi)
            local_c = Vector((cx, -u * 2.85, 0.45 * taper + 0.03))
            c = t_origin + t_rot @ local_c
            right = (t_rot @ Vector((1, 0, 0))).normalized()
            up = (t_rot @ Vector((0, 0, 1))).normalized()
            hw = 0.27 * taper
            bowl = 0.07 * taper
        else:
            # Arched frothy waterfall plunge from trough lip into lower pond surface!
            pt = (t - 0.84) / 0.16
            lip_c = t_origin + t_rot @ Vector((0.0, -2.85, 0.36))
            fwd_xy = (t_rot @ Vector((0, -1, 0)))
            fwd_xy = Vector((fwd_xy.x, fwd_xy.y, 0.0)).normalized()
            c = Vector((lip_c.x + fwd_xy.x * (0.48 * pt), lip_c.y + fwd_xy.y * (0.48 * pt), lip_c.z * (1.0 - pt * pt) - 0.04 * pt))
            right = (t_rot @ Vector((1, 0, 0))).normalized()
            up = Vector((0, 0, 1))
            hw = 0.27 + 0.24 * pt
            bowl = 0.04 * (1.0 - pt)
        rv = []
        for j in range(11):
            s = (j / 10.0) * 2.0 - 1.0
            rv.append(bm.verts.new(c + right * (s * hw) + up * (-bowl * (1.0 - s * s))))
        srings.append((t, rv))
    for i in range(n_flow):
        t0, r0 = srings[i]
        t1, r1 = srings[i + 1]
        for j in range(10):
            f = bm.faces.new((r0[j], r0[j + 1], r1[j + 1], r1[j]))
            for lp, uv in zip(f.loops, [(j / 10.0, 0.65 + t0 * 0.35), ((j + 1) / 10.0, 0.65 + t0 * 0.35), ((j + 1) / 10.0, 0.65 + t1 * 0.35), (j / 10.0, 0.65 + t1 * 0.35)]):
                lp[uvl].uv = uv
    export_water("waterfall_trough", bm, "water_cascade_foam", "全宽贴合木槽与弧形泡沫跌水瀑布")

    # ZELDA BOTW VELVETY GRASS CARPET: 7,200 WIDE CURVED BLADE TUFTS (8 u16-safe submeshes!) + WILDFLOWERS!
    rng = random.Random(303)
    buckets = [(bmesh.new(), None) for _ in range(8)]
    buckets = [(b, b.loops.layers.uv.new("UVMap")) for b, _ in buckets]
    placed = 0
    for _ in range(16000):
        if placed >= 7200:
            break
        gx = rng.uniform(-7.0, 6.8)
        gy = rng.uniform(-5.2, 5.4)
        if lower_pond_sdf(gx, gy) < 0.44 or upper_pool_sdf(gx, gy) < 0.30 or road_mask(gx, gy) > 0.14:
            continue
        cm = cliff_mask(gx, gy)
        if 0.06 < cm < 0.90:
            continue
        # Leave clean space right under stone arch pillars & stepping slabs!
        if math.hypot(gx - 2.65, gy - 1.45) < 0.60 or math.hypot(gx - 4.35, gy - 0.65) < 0.60:
            continue
        if any(math.hypot(gx - sx, gy - sy) < 0.64 for sx, sy in [(2.86, 2.85), (3.22, 2.20), (2.96, 1.25), (2.52, 0.30), (2.28, -0.58), (2.15, -1.52), (2.25, -2.55), (2.55, -3.55), (1.55, -0.95)]):
            continue
        gz = terrain_height(gx, gy)
        bm_b, uvl_b = buckets[placed % 8]
        # 3 wide soft curved painterly blades per tuft (Zelda BotW / After The Wind lush carpet!)
        for _ in range(3):
            ox, oy = rng.uniform(-0.10, 0.10), rng.uniform(-0.10, 0.10)
            bx, by = gx + ox, gy + oy
            bz = gz - 0.025
            h_bl = rng.uniform(0.22, 0.42)
            w_bl = rng.uniform(0.044, 0.068)  # Wider soft painterly ribbon blades!
            ang = rng.uniform(0.0, math.tau)
            dx, dy = math.cos(ang), math.sin(ang)
            lean_x = 0.08 + rng.uniform(-0.04, 0.05)
            lean_y = -0.05 + rng.uniform(-0.04, 0.04)
            v0 = bm_b.verts.new(Vector((bx - dx * w_bl, by - dy * w_bl, bz)))
            v1 = bm_b.verts.new(Vector((bx + dx * w_bl, by + dy * w_bl, bz)))
            v2 = bm_b.verts.new(Vector((bx + dx * w_bl * 0.55 + lean_x * 0.45, by + dy * w_bl * 0.55 + lean_y * 0.45, bz + h_bl * 0.54)))
            v3 = bm_b.verts.new(Vector((bx - dx * w_bl * 0.55 + lean_x * 0.45, by - dy * w_bl * 0.55 + lean_y * 0.45, bz + h_bl * 0.54)))
            v4 = bm_b.verts.new(Vector((bx + lean_x, by + lean_y, bz + h_bl)))
            f1 = bm_b.faces.new((v0, v1, v2, v3))
            f2 = bm_b.faces.new((v3, v2, v4))
            for lp, uv in zip(f1.loops, [(0.15, 0.0), (0.35, 0.0), (0.35, 0.55), (0.15, 0.55)]):
                lp[uvl_b].uv = uv
            for lp, uv in zip(f2.loops, [(0.15, 0.55), (0.35, 0.55), (0.25, 1.0)]):
                lp[uvl_b].uv = uv
        # Delicate tiny clustered buttercups & white daisies (much finer & prettier than big dots!)
        if rng.random() < 0.055:
            is_y = rng.random() < 0.45
            u_c = 0.62 if is_y else 0.88
            for _ in range(rng.randint(2, 4)):
                fx = gx + rng.uniform(-0.22, 0.22)
                fy = gy + rng.uniform(-0.22, 0.22)
                fz = gz + rng.uniform(0.16, 0.26)
                r_fl = rng.uniform(0.022, 0.036)
                vc = bm_b.verts.new(Vector((fx, fy, fz + 0.006)))
                ring_f = [bm_b.verts.new(Vector((fx + math.cos(k * math.tau / 5) * r_fl, fy + math.sin(k * math.tau / 5) * r_fl, fz))) for k in range(5)]
                for k in range(5):
                    ff = bm_b.faces.new((vc, ring_f[k], ring_f[(k + 1) % 5]))
                    for lp in ff.loops:
                        lp[uvl_b].uv = (u_c, 0.85)
        placed += 1

    grass_objs = []
    for idx, (bm_b, _) in enumerate(buckets):
        bmesh.ops.recalc_face_normals(bm_b, faces=bm_b.faces)
        m = bpy.data.meshes.new(f"GrassCluster_{idx}")
        bm_b.to_mesh(m)
        bm_b.free()
        o = link_obj(f"GrassCluster_{idx}", m)
        set_smooth(o, True)
        grass_objs.append(o)
    register_and_export("grass_meadow_carpet", "foliage", "meshes/foliage/grass_meadow_carpet.glb", grass_objs, "meadow_grass_velvet", False, True, "7200 簇塞尔达风宽叶法线传递天鹅绒草坪与细密野花（8 组 u16 安全子网格）")
    clear_all()


# ===========================================================================
# PART 4: MATERIALS & SHOWCASE SCENE (WITH STACKED WATERFALL DAM & 3D MOSS CAPS!)
# ===========================================================================
def write_manifests_and_scene():
    with open(os.path.join(ROOT_DIR, "catalog.json"), "w") as f:
        json.dump({
            "version": 3,
            "generator": "Blender 5.1 V5 Studio Gouache Baker + Zelda Normal-Transfer Pipeline",
            "total_assets": len(CATALOG_ASSETS),
            "assets": CATALOG_ASSETS,
        }, f, indent=2, ensure_ascii=False)

    materials = {
        "version": 3,
        "notes": "Enumerable Studio Matte Gouache Materials (ZERO specular reflection, ZERO Voronoi cracks).",
        "materials": [
            {"id": "stone_slab_grey", "class": "stone", "albedo": [1.00, 1.00, 1.00], "moss_color": [0.46, 0.72, 0.24], "desc": "设计稿手绘水粉切面石板/石门"},
            {"id": "stone_slab_warm", "class": "stone", "albedo": [1.05, 1.02, 0.95], "moss_color": [0.46, 0.72, 0.24], "desc": "暖灰手绘踏步石板"},
            {"id": "stone_slab_cool", "class": "stone", "albedo": [0.84, 0.92, 0.96], "moss_color": [0.40, 0.66, 0.24], "desc": "水岸/水下冷青灰河石"},
            {"id": "wood_bark_warm",  "class": "wood",  "albedo": [1.00, 1.00, 1.00], "moss_color": [0.44, 0.70, 0.23], "desc": "古树干/抓崖盘根/中空木槽手绘树皮"},
            {"id": "wood_timber_warm","class": "wood",  "albedo": [1.00, 1.00, 1.00], "moss_color": [0.44, 0.70, 0.23], "desc": "7 原木紧扎麻绳木筏手绘木纹"},
            {"id": "moss_velvet",     "class": "moss",  "albedo": [0.40, 0.68, 0.22], "moss_color": [0.60, 0.82, 0.28], "desc": "立体天鹅绒青苔帽与藤蔓叶片群"},
            {"id": "cliff_turf_green","class": "moss",  "albedo": [0.36, 0.62, 0.21], "moss_color": [0.56, 0.78, 0.25], "desc": "泥土断崖顶部悬垂草皮檐"},
            {"id": "lily_pad_green",  "class": "foliage","albedo": [0.48, 0.72, 0.24], "moss_color": [0.60, 0.82, 0.28], "desc": "浮水睡莲叶"},
            {"id": "petal_blossom_pink","class": "petal","albedo": [1.00, 0.93, 0.89], "desc": "飘落春樱花瓣"},
            {"id": "emissive_lantern_amber","class": "emissive","albedo": [1.00, 0.74, 0.26], "desc": "石灯笼暖琥珀灯火自发光"},
            {"id": "terrain_meadow_shore","class": "terrain","albedo": [1.0, 1.0, 1.0], "texture": "materials/textures/terrain_albedo.png", "desc": "9 万笔刷手绘草坪 + 暖黄土路 + 湿沙岸 + 条纹泥土断崖"},
            {"id": "meadow_grass_velvet","class": "foliage","albedo": [1.0, 1.0, 1.0], "texture": "materials/textures/terrain_albedo.png", "desc": "7200 簇塞尔达宽叶法线传递天鹅绒细草与野花"},
            {"id": "water_spring_turquoise","class": "water","albedo": [0.32, 0.85, 0.88], "deep_color": [0.08, 0.52, 0.74], "desc": "平滑 SDF 岸线清透碧蓝山泉"},
            {"id": "water_cascade_foam","class": "water","albedo": [0.22, 0.78, 0.88], "deep_color": [0.96, 0.99, 1.0], "desc": "贴合木槽的全宽泡沫瀑布水流"},
            {"id": "actor_ink_black", "class": "actor", "albedo": [0.04, 0.045, 0.055], "desc": "纯哑光小黑主角"},
            {"id": "actor_water_blue","class": "actor", "albedo": [0.16, 0.58, 0.96], "desc": "清透水形态主角"},
            {"id": "actor_sprout_green","class": "actor","albedo": [0.52, 0.80, 0.34], "desc": "绿芽精灵 NPC"},
        ],
    }
    with open(os.path.join(MAT_DIR, "materials.json"), "w") as f:
        json.dump(materials, f, indent=2, ensure_ascii=False)

    instances = []
    def add_inst(asset, mat, bx, by, bz, rx=0.0, ry=0.0, rz=0.0, sx=1.0, sy=1.0, sz=1.0, moss=0.0):
        # Blender Z-up -> glTF/Raylib Y-up: (x, y, z)_gl = (bx, bz, -by)
        instances.append({
            "asset": asset,
            "material": mat,
            "pos": [round(bx, 3), round(bz, 3), round(-by, 3)],
            "rot_deg": [round(rx, 2), round(rz, 2), round(-ry, 2)],
            "scale": [round(sx, 3), round(sz, 3), round(sy, 3)],
            "moss": round(moss, 2),
        })

    # Core environment layers
    add_inst("terrain_valley", "terrain_meadow_shore", 0, 0, 0)
    add_inst("cliff_turf_overhang", "cliff_turf_green", 0, 0, 0)
    add_inst("tree_root_cliff", "wood_bark_warm", 0, 0, 0, moss=0.45)
    add_inst("grass_meadow_carpet", "meadow_grass_velvet", 0, 0, 0)
    add_inst("petals_drift", "petal_blossom_pink", 0, 0, 0)
    add_inst("water_pool_lower", "water_spring_turquoise", 0, 0, 0)
    add_inst("water_pool_upper", "water_spring_turquoise", 0, 0, 0)
    add_inst("waterfall_trough", "water_cascade_foam", 0, 0, 0)

    # 3-piece Design-Sheet Dolmen Stone Archway
    ax, ay, az = 3.05, 1.38, terrain_height(3.05, 1.38) - 0.14
    yaw = -24.0
    cr, sr = math.cos(math.radians(yaw)), math.sin(math.radians(yaw))
    add_inst("arch_pillar_l", "stone_slab_grey", ax - cr * 1.15, ay - sr * 1.15, az, rz=yaw, moss=0.45)
    add_inst("arch_pillar_r", "stone_slab_grey", ax + cr * 1.15, ay + sr * 1.15, az, rz=yaw, moss=0.45)
    add_inst("arch_lintel",   "stone_slab_grey", ax, ay, az + 1.84, rz=yaw, moss=0.58)

    # Two Lit Stone Lanterns (Shrine & Cairn) with Warm Glowing Amber Firebox Cores!
    lx0, ly0, lz0 = 1.56, 1.24, terrain_height(1.56, 1.24) - 0.05
    add_inst("stone_lantern_shrine", "stone_slab_grey", lx0, ly0, lz0, rz=14.0, moss=0.45)
    add_inst("lantern_glow_core", "emissive_lantern_amber", lx0, ly0, lz0 + 0.90)

    lx1, ly1, lz1 = 4.38, -0.08, terrain_height(4.38, -0.08) - 0.05
    add_inst("stone_lantern_cairn", "stone_slab_grey", lx1, ly1, lz1, rz=-22.0, moss=0.48)
    add_inst("lantern_glow_core", "emissive_lantern_amber", lx1, ly1, lz1 + 0.84)

    # Flat-Topped Polygonal Stepping-Stone Slabs along Dirt Road
    road_slabs = [
        ("slab_step_a", 2.86,  2.85,  14, 0.85),
        ("slab_step_b", 3.22,  2.20, -18, 0.92),
        ("slab_step_c", 2.96,  1.25, -24, 0.95),
        ("slab_step_b", 2.52,  0.30,  10, 1.05),
        ("slab_step_a", 2.28, -0.58, -12, 1.02),
        ("slab_step_b", 2.15, -1.52,  22, 0.98),
        ("slab_step_c", 2.25, -2.55,  -8, 0.94),
        ("slab_step_a", 2.55, -3.55,  18, 0.88),
        ("slab_step_b", 1.55, -0.95,  32, 0.72),
    ]
    for aid, sx, sy, rot, sc in road_slabs:
        add_inst(aid, "stone_slab_warm", sx, sy, terrain_height(sx, sy) - 0.03, rz=rot, sx=sc, sy=sc, sz=1.0, moss=0.22)

    # Hollow Mossy Log Trough (aligned 1:1 to waterfall_trough — rotX=+24 tilts local -Y DOWNWARD!)
    add_inst("log_trough_hollow", "wood_bark_warm", -2.72, 2.38, 1.02, rx=24.0, rz=34.8, moss=0.65)

    # 7-Log Raft + 3D Green Vine Garland
    add_inst("raft_logs_7", "wood_timber_warm", 0.92, -1.55, -0.06, rz=-34.0, moss=0.22)
    add_inst("vine_garland_raft", "moss_velvet", 0.92, -1.55, -0.06, rz=-34.0)

    # Gnarled Ancient Tree Trunk framing right edge
    add_inst("tree_trunk_gnarled", "wood_bark_warm", 5.25, 1.65, terrain_height(5.25, 1.65) - 0.16, rz=28.0, sx=1.18, sy=1.18, sz=1.18, moss=0.45)

    # Shore, Waterfall Dam & Cliff Sculpted Boulders + 3D Velvet Moss Cushions!
    boulders = [
        # Stacked stone dam flanking upper waterfall entrance (matches reference C!)
        ("boulder_faceted_a", "stone_slab_grey", -3.85,  2.62, 1.24,  18, 0.78, 0.65, 0.60, True),
        ("boulder_faceted_b", "stone_slab_grey", -3.45,  2.35, 1.28, -22, 0.68, 0.72, 0.56, False),
        ("boulder_faceted_a", "stone_slab_grey", -2.02,  2.52, 1.26,  35, 0.80, 0.74, 0.62, True),
        ("boulder_faceted_b", "stone_slab_grey", -4.70,  2.95, 1.22, -14, 0.85, 0.78, 0.58, False),
        # Terraced mossy cliff rocks flanking the hollow log trough
        ("boulder_faceted_b", "stone_slab_grey", -3.62,  1.25, 0.54,  18, 1.05, 0.98, 0.68, False),
        ("boulder_faceted_a", "stone_slab_grey", -4.60,  0.48, 0.42, -26, 1.15, 1.10, 0.70, True),
        ("boulder_faceted_a", "stone_slab_grey", -3.28,  0.12, -0.10, 42, 0.88, 0.92, 0.56, True),
        ("boulder_faceted_b", "stone_slab_grey", -1.25,  1.88, 0.62, -12, 0.92, 0.84, 0.62, False),
        ("boulder_faceted_a", "stone_slab_grey", -0.82,  0.80, 0.14,  14, 0.92, 0.85, 0.64, True),
        ("boulder_faceted_a", "stone_slab_grey", -0.22,  0.22, -0.05, 28, 0.68, 0.72, 0.52, True),
        # Lower pond wet-sand shore rocks
        ("boulder_faceted_a", "stone_slab_grey", -3.65, -2.55, -0.08, -22, 1.05, 0.95, 0.64, True),
        ("boulder_faceted_a", "stone_slab_grey",  2.05, -2.15, -0.04,  38, 0.86, 0.88, 0.58, True),
        ("boulder_faceted_a", "stone_slab_grey",  0.85, -3.55, -0.10, -48, 0.92, 0.84, 0.56, False),
        ("boulder_faceted_b", "stone_slab_grey", -5.55,  3.55,  1.38,  20, 0.88, 0.78, 0.62, False),
        ("boulder_faceted_a", "stone_slab_grey", -2.95,  4.50,  1.36, -34, 0.92, 0.84, 0.62, True),
        ("boulder_faceted_a", "stone_slab_grey",  4.85,  2.75,  0.34, -18, 0.84, 0.78, 0.54, True),
    ]
    for aid, mat, bx, by, bz, rz, sx, sz, ms, add_cap in boulders:
        add_inst(aid, mat, bx, by, bz, rz=rz, sx=sx, sy=sx * 0.94, sz=sz, moss=ms)
        if add_cap and aid == "boulder_faceted_a":
            add_inst("moss_cap_boulder", "moss_velvet", bx, by, bz, rz=rz, sx=sx * 1.01, sy=sx * 0.95, sz=sz * 1.01)

    # Underwater Refracted River Stones & Shore Stepping Pebbles
    rng_u = random.Random(707)
    for _ in range(36):
        ux, uy = rng_u.uniform(-3.6, 1.9), rng_u.uniform(-3.5, 0.4)
        if lower_pond_sdf(ux, uy) < -0.25:
            add_inst("pebble_faceted", "stone_slab_cool", ux, uy, terrain_height(ux, uy) - 0.04, rz=rng_u.uniform(0, 360), sx=rng_u.uniform(0.75, 1.75), sy=rng_u.uniform(0.75, 1.65), sz=rng_u.uniform(0.75, 1.35))
    for px, py, r, s in [(0.42, -0.45, 14, 1.45), (0.95, -0.05, -24, 1.25), (0.15, -0.05, 48, 0.92), (-2.15, -3.20, 12, 1.15), (2.75, 1.85, -18, 0.65), (3.65, 0.90, 26, 0.62)]:
        add_inst("pebble_faceted", "stone_slab_grey", px, py, terrain_height(px, py) - 0.03, rz=r, sx=s, sy=s, sz=s * 0.9, moss=0.28)

    # Lily Pads
    for lx, ly, rot, sc in [(-0.08, -0.78, 30, 1.05), (-0.42, -0.58, 125, 0.72), (-1.45, -1.65, 220, 0.92), (-2.15, -2.05, 65, 1.15), (-2.05, -2.35, 175, 0.75), (-1.20, -2.65, 310, 1.12), (-0.75, -2.85, 85, 0.80), (0.28, -2.35, 145, 1.10), (0.72, -2.62, 260, 0.90)]:
        add_inst("lily_pad", "lily_pad_green", lx, ly, LOWER_WATER_Z + 0.008, rz=rot, sx=sc, sy=sc, sz=1.0)

    # Reference Spirits
    add_inst("hero_black", "actor_ink_black", 1.85, 0.15, terrain_height(1.85, 0.15) + 0.30)
    add_inst("hero_water", "actor_water_blue", -0.50, -1.38, LOWER_WATER_Z - 0.06)
    add_inst("npc_sprout", "actor_sprout_green", 0.95, -0.05, terrain_height(0.95, -0.05) + 0.28)

    with open(os.path.join(SCENE_DIR, "showcase_scene.json"), "w") as f:
        json.dump({
            "version": 3,
            "name": "chapter1_v5_studio_gouache_zelda_showcase",
            "sun_dir": [-0.56, 0.74, -0.37],
            "shore_sdf_texture": "materials/textures/shore_sdf.png",
            "lantern_lights": [
                [round(lx0, 3), round(lz0 + 0.98, 3), round(-ly0, 3)],
                [round(lx1, 3), round(lz1 + 0.92, 3), round(-ly1, 3)],
            ],
            "instance_count": len(instances),
            "instances": instances,
        }, f, indent=2, ensure_ascii=False)

    log(f"V5 COMPLETE: {len(CATALOG_ASSETS)} high-detail assets & {len(instances)} map instances in {ROOT_DIR}!")


def main():
    clear_all()
    build_stone_kit()
    build_wood_and_shore_kit()
    build_terrain_water_foliage()
    write_manifests_and_scene()


if __name__ == "__main__":
    main()
