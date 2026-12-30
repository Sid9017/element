#!/usr/bin/env python3
"""
Standardized Blender 5.1 prop importer for Elements (Rust + raylib-sys 6.0 / GLES 3.0).

Converts raw Tripo Studio GLB hero assets into game-ready pure-matte assets:
  1. Joins multi-mesh hierarchies, applies transforms, normalizes Y-up meter scale & bottom-center pivot (0, 0, 0).
  2. Welds unwelded UV-seam vertices (Merge by Distance) so decimation never cracks seams.
  3. Collapse-decimates to the Gizlet OS triangle budget (default 2,500-5,000 tris).
  4. Smart UV unwraps and bakes 1024x1024 pure-matte diffuse albedo (High -> Low)
     + Cycles Metal GPU raytraced Ambient Occlusion into Alpha (`RGB = albedo, A = AO`).
  5. Exports raylib-compatible PNG-embedded GLB (zero JPEG warnings in raylib-sys) + `<id>_rgba.png`.

Single-prop incremental usage (standard workflow for new/replaced props):
  blender --background --python tools/scene/import_prop.py -- \\
    --id 08_stone_bell --input path/to/raw.glb --tris 4000 --axis y --size 2.2

Batch usage (every Chapter 1 model whose raw file lies in the folder, or only some of them):
  blender --background --python tools/scene/import_prop.py -- \\
    --batch-dir path/to/raw_dir [--only 29,30] [--out-dir assets/scene/props]

A model whose parts move or light up on their own comes apart first, one GLB and one texture per part, the curb of the
sanctuary pool is bent to the pool's rim, and the water spirits are painted like water: see `parts.py`.
"""

import argparse
import json
import math
import os
import sys
import bpy
import bmesh
import numpy as np
from mathutils import Vector

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from parts import BENDS, EYES, HEWN, INK, HULLS, OTHER_INK, SPLITS, WATERY, draw_eyes, move_points, points_of, seat, stretch, turned, watery  # noqa: E402

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DEFAULT_PROPS_DIR = os.path.join(REPO_ROOT, "assets", "scene", "props")

# Chapter 1 batch specs: (id, raw_filename_candidates, target_tris, scale_axis, target_meters, rot_y_deg). Models that come apart or are
# bent say in `parts.py` how many triangles each part gets, or how large they become.
CH1_BATCH_SPECS = [
    ("01_dolmen_stone_arch", ["01_dolmen_stone_arch.glb"], 4500, "x", 3.80, 0.0),
    ("02_stone_lantern_cairn", ["02_stone_lantern_cairn.glb"], 4000, "y", 1.60, 0.0),
    ("03_stone_lantern_shrine", ["03_stone_lantern_shrine.glb"], 2800, "y", 1.60, 0.0),
    ("04_hollow_log_trough", ["04_hollow_log_trough.glb"], 4000, "z", 2.95, 0.0),
    ("05_vine_wooden_raft", ["05_vine_wooden_raft.glb"], 4500, "max_xz", 2.15, 0.0),
    ("06_gnarled_cliff_tree", ["06_gnarled_cliff_tree.glb"], 5000, "y", 3.45, 0.0),
    ("07_mossy_boulder_hero", ["07_mossy_boulder_hero_h3_clean.glb", "07_mossy_boulder_hero.glb"], 2500, "max_xz", 1.55, 0.0),
    ("08_dew_stone_basin", ["08_dew_stone_basin.glb", "08_dew_stone_basin_raw.glb"], 3000, "bend", 0.0, 0.0),
    ("09_standing_monolith", ["09_standing_monolith.glb"], 2600, "y", 1.40, 0.0),
    ("10_flagstone_slab", ["10_flagstone_slab.glb"], 1600, "max_xz", 1.25, 0.0),
    ("11_river_pebble_cluster", ["11_river_pebble_cluster.glb"], 1800, "max_xz", 0.68, 0.0),
    ("12_rolling_counterweight_stone", ["12_rolling_counterweight_stone.glb"], 2200, "max_xz", 0.96, 0.0),
    ("13_cracked_weather_slab", ["13_cracked_weather_slab.glb"], 2600, "max_xz", 1.60, 0.0),
    ("14_stone_chime_pillar", ["14_stone_chime_pillar.glb"], 2800, "y", 1.50, 0.0),
    ("15_grotto_alcove_arch", ["15_grotto_alcove_arch.glb"], 4500, "max_xz", 3.20, 0.0),
    ("16_meadow_grass_tuft", ["16_meadow_grass_tuft.glb"], 2200, "max_xz", 0.55, 0.0),
    ("17_wildflower_cluster", ["17_wildflower_cluster.glb"], 2600, "max_xz", 0.62, 0.0),
    ("18_fern_understory_bush", ["18_fern_understory_bush.glb"], 2800, "max_xz", 1.05, 0.0),
    ("19_lily_pad_duckweed", ["19_lily_pad_duckweed.glb"], 2200, "max_xz", 0.85, 0.0),
    ("20_bounce_mushroom_cluster", ["20_bounce_mushroom_cluster.glb"], 2800, "max_xz", 0.95, 0.0),
    ("21_moss_cushion_vines", ["21_moss_cushion_vines.glb"], 3600, "max_xz", 1.35, 0.0),
    ("22_meadow_soil_path_tile", ["22_meadow_soil_path_tile.glb"], 2400, "max_xz", 2.00, 0.0),
    ("23_earth_cliff_bank_module", ["23_earth_cliff_bank_module.glb"], 3200, "max_xz", 3.20, 0.0),
    ("24_wet_fissure_seepage_rock", ["24_wet_fissure_seepage_rock.glb"], 3600, "max_xz", 2.60, 0.0),
    ("25_ancient_canopy_tree", ["25_ancient_canopy_tree.glb"], 4800, "y", 4.90, 0.0),
    ("26_seesaw_log_wedge", ["26_seesaw_log_wedge.glb"], 3200, "max_xz", 3.60, 0.0),
    ("27_wooden_waterwheel_mill", ["27_wooden_waterwheel_mill.glb"], 4500, "max_xz", 1.65, 0.0),
    ("28_resonant_stone_key", ["28_resonant_stone_key.glb"], 2000, "max_xz", 0.68, 0.0),
    ("29_water_spirit_mother", ["29_water_spirit_mother_raw.glb"], 3000, "y", 3.45, 0.0),
    ("30_water_sprite_baby", ["30_water_sprite_baby_raw.glb"], 1800, "y", 0.78, 0.0),
    ("31_mossy_shell_beetle", ["31_mossy_shell_beetle_raw.glb"], 0, "x", 0.90, 0.0),
    ("32_airy_spore_bouncer", ["32_airy_spore_bouncer_raw.glb"], 2200, "y", 1.24, 0.0),
    ("33_floaty_burr_bud", ["33_floaty_burr_bud_raw.glb"], 0, "y", 0.74, 0.0),
    ("34_frost_bounce_mushroom", ["34_frost_bounce_mushroom_raw.glb"], 1900, "box", (1.65, 0.88, 1.65), 0.0),
    ("35_alpine_snow_pine", ["35_alpine_snow_pine_raw.glb"], 2200, "y", 5.20, 0.0),
    ("36_bramble_vine_barrier", ["36_bramble_vine_barrier_raw.glb"], 4200, "x", 4.20, 0.0),
    ("37_cracked_stone_cage", ["37_cracked_stone_cage_raw.glb"], 2600, "max_xz", 2.95, 0.0),
    ("38_full_snow_summit_pine", ["38_full_snow_summit_pine_raw.glb"], 2000, "y", 5.35, 0.0),
    ("39_sanctuary_socket_curb", ["39_sanctuary_socket_curb_raw.glb"], 3400, "bend", 0.0, 0.0),
    ("40_dry_stone_stair_flight", ["40_dry_stone_stair_flight_raw.glb"], 1800, "box", (4.80, 1.72, 2.60), 0.0),
    ("41_evergreen_alpine_pine", ["41_evergreen_alpine_pine_raw.glb"], 1800, "y", 5.20, 0.0),
    ("42_layered_cliff_buttress", ["42_layered_cliff_buttress_raw.glb"], 2400, "max_xz", 3.80, 0.0),
    ("43_shortcut_mossy_log", ["43_shortcut_mossy_log_raw.glb"], 1800, "box", (2.30, 1.66, 10.90), 0.0),
    ("44_saddle_timber_bridge", ["44_saddle_timber_bridge_raw.glb"], 3200, "box", (3.40, 1.60, 11.00), 0.0),
    ("45_fragile_moss_pillar", ["45_fragile_moss_pillar_raw.glb"], 1300, "bend", 0.0, 0.0),
    ("46_snowy_summit_stone_wall", ["46_snowy_summit_stone_wall_raw.glb"], 1700, "x", 4.20, -90.0),
    ("47_ice_slalom_pine_gate", ["47_ice_slalom_pine_gate_raw.glb"], 0, "x", 3.60, 0.0),
    ("48_woven_root_skybridge", ["48_woven_root_skybridge_raw.glb"], 2600, "bend", 0.0, 0.0),
    ("49_mossy_timber_dock", ["49_mossy_timber_dock_raw.glb"], 2000, "box", (5.00, 1.25, 6.40), 0.0),
    ("50_creek_cattail_reeds", ["50_creek_cattail_reeds_raw.glb"], 1300, "y", 2.15, 0.0),
    ("51_stone_sluice_gate", ["51_stone_sluice_gate_raw.glb"], 0, "x", 2.60, 0.0),
    ("52_dewdrop_ring_blossom", ["52_dewdrop_ring_blossom_raw.glb"], 0, "y", 2.40, 0.0),
    ("53_silvergrass_plume_clump", ["53_silvergrass_plume_clump_raw.glb"], 2400, "y", 2.30, 0.0),
    ("54_ruin_curved_wall_segment", ["54_ruin_curved_wall_segment_raw.glb"], 1300, "bend", 0.0, 0.0),
    ("55_dense_hedge_shrub_border", ["55_dense_hedge_shrub_border_raw.glb"], 1000, "box", (2.80, 1.10, 1.70), 0.0),
    ("56_pentatonic_chime_pad", ["56_pentatonic_chime_pad_raw.glb"], 1300, "max_xz", 2.10, 0.0),
    ("57_crown_pedestal", ["57_crown_pedestal_raw.glb"], 1000, "y", 1.45, 0.0),
    ("58_golden_sprite_crown", ["58_golden_sprite_crown_raw.glb"], 900, "max_xz", 0.28, 0.0),
    ("59_hollow_root_citadel", ["59_hollow_root_citadel_raw.glb"], 5000, "bend", 0.0, 0.0),
    ("60_waterwheel_twig_jam", ["60_waterwheel_twig_jam_raw.glb"], 1500, "x", 1.40, 0.0),
    ("61_ice_start_crystal", ["61_ice_start_crystal_raw.glb"], 1000, "y", 1.00, 0.0),
    ("62_chime_capstone", ["62_chime_capstone_raw.glb"], 1000, "bend", 0.0, 0.0),
    ("63_trailside_stump", ["63_trailside_stump_raw.glb"], 900, "box", (1.40, 0.72, 1.34), 0.0),
    ("65_snowdrift_boulder", ["65_snowdrift_boulder_raw.glb"], 800, "max_xz", 2.40, 0.0),
    ("66_spiky_pinecone_roller", ["66_spiky_pinecone_roller_raw.glb"], 2200, "y", 0.88, 22.0),
    ("67_wind_puff_moss_toad", ["67_wind_puff_moss_toad_raw.glb"], 2200, "y", 0.92, 24.0),
]
# These are small on the screen or plain: half as many dots along their texture do.
SMALL = {
    "61_ice_start_crystal", "60_waterwheel_twig_jam", "63_trailside_stump", "65_snowdrift_boulder", "50_creek_cattail_reeds",
    "53_silvergrass_plume_clump",
}
# A whole building: twice as many.
LARGE = {"59_hollow_root_citadel"}


def dots_along(asset_id, usual):
    return usual // 2 if asset_id in SMALL else usual * 2 if asset_id in LARGE else usual


def configure_cycles_metal():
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
    except Exception:
        scene.cycles.device = "CPU"
    scene.cycles.samples = 16
    scene.cycles.use_denoising = False
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"
    return scene


def load_raw(in_glb, rot_y_deg):
    """The whole Tripo model as one object, already turned."""
    bpy.ops.import_scene.gltf(filepath=in_glb)
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    if not meshes:
        raise RuntimeError(f"No mesh objects found in {in_glb}")
    bpy.context.view_layer.update()

    bpy.ops.object.select_all(action="DESELECT")
    for m in meshes:
        m.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    if len(meshes) > 1:
        bpy.ops.object.join()
    high = bpy.context.view_layer.objects.active
    high.name = "HighPoly"
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)

    if abs(rot_y_deg) > 1e-3:
        move_points(high, turned(points_of(high), rot_y_deg))
    return high


def settle(high, target_axis, target_len):
    """Scales the model to metres and stands it on the origin, the middle of its base there. On the axis `box` the length
    is a triple `(x, up, z)`: every measure is given, and the model stretched to them."""
    if target_axis == "box":
        stretch(high, *target_len)
        return
    pts = points_of(high)
    mn, mx = pts.min(axis=0), pts.max(axis=0)
    sz = mx - mn
    axis_map = {"x": sz[0], "y": sz[2], "z": sz[1], "max_xz": max(sz[0], sz[1]), "max": max(sz)}
    scale = target_len / max(axis_map[target_axis], 1e-5)
    move_points(high, (pts - [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, mn[2]]) * scale)


def make_matte(high):
    for slot in high.material_slots:
        mat = slot.material
        if not mat or not mat.node_tree:
            continue
        nt = mat.node_tree
        for node in nt.nodes:
            if node.type == "BSDF_PRINCIPLED":
                for inp_name, val in [("Metallic", 0.0), ("Roughness", 1.0), ("Specular IOR Level", 0.0), ("Specular", 0.0)]:
                    if inp_name in node.inputs:
                        for link in list(node.inputs[inp_name].links):
                            nt.links.remove(link)
                        node.inputs[inp_name].default_value = val


def process_one(asset_id, in_glb, out_dir, target_tris, target_axis, target_len, rot_y_deg=0.0, tex_size=1024):
    """Imports one Tripo model. Returns what came of it, one entry per part."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = configure_cycles_metal()
    high = load_raw(in_glb, rot_y_deg)
    if asset_id in BENDS:
        BENDS[asset_id](high)
    else:
        settle(high, target_axis, target_len)
    if asset_id in EYES:
        draw_eyes(high, EYES[asset_id], OTHER_INK.get(asset_id, INK))
    make_matte(high)
    if asset_id not in SPLITS:
        return [make_game_mesh(scene, asset_id, high, out_dir, target_tris, tex_size)]
    made = []
    for part in SPLITS[asset_id](high):
        at = (0.0, 0.0, 0.0) if part.get("stays") else seat(part["mesh"], part.get("middle"))
        info = make_game_mesh(scene, part["id"], part["mesh"], out_dir, part["tris"], part.get("tex", tex_size))
        made.append({**info, "at_m": [round(v, 4) for v in at]})
    return made


def show_only(scene, *shown):
    """Nothing else is there while a texture is baked: other parts would throw their shade on it."""
    for obj in scene.objects:
        obj.hide_render = obj.hide_viewport = obj not in shown


def is_sound(obj):
    """Whether the mesh is closed and all of it looks outward, as Tripo's newer models do. Reducing it keeps that."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    torn = sum(not edge.is_contiguous for edge in bm.edges)
    sound = torn <= len(bm.edges) * 1e-4 and bm.calc_volume(signed=True) > 0.0
    bm.free()
    return sound


def look_outward(low, diag):
    """Turns every connected piece of the mesh so that its faces look outward."""
    bm_n = bmesh.new()
    bm_n.from_mesh(low.data)
    bm_n.faces.ensure_lookup_table()
    visited = set()
    islands = []
    for f in bm_n.faces:
        if f.index in visited:
            continue
        stack = [f]
        comp = []
        visited.add(f.index)
        while stack:
            cur = stack.pop()
            comp.append(cur)
            for e in cur.edges:
                if len(e.link_faces) == 2:
                    for nf in e.link_faces:
                        if nf.index not in visited:
                            visited.add(nf.index)
                            stack.append(nf)
        islands.append(comp)
    island_idxs = [[c.index for c in comp] for comp in islands]
    for comp in islands:
        bmesh.ops.recalc_face_normals(bm_n, faces=comp)
    bm_n.to_mesh(low.data)
    bm_n.free()
    low.data.update()

    # Verify each island's winding against outward ray-hits on the mesh itself (catches double-shell / concave flips)
    bm_v = bmesh.new()
    bm_v.from_mesh(low.data)
    bm_v.faces.ensure_lookup_table()
    eps = max(1e-4, diag * 0.001)
    flipped_any = False
    for idxs in island_idxs:
        sample_idxs = idxs[::max(1, len(idxs) // 24)][:24]
        inward_votes = 0
        outward_votes = 0
        for fi in sample_idxs:
            f = bm_v.faces[fi]
            c_pt = f.calc_center_median()
            n_dir = f.normal.normalized()
            if n_dir.length < 0.5:
                continue
            hit_pos, _, _, _ = low.ray_cast(c_pt + n_dir * eps, n_dir)
            hit_neg, _, _, _ = low.ray_cast(c_pt - n_dir * eps, -n_dir)
            if hit_pos and not hit_neg:
                inward_votes += 1
            elif hit_neg and not hit_pos:
                outward_votes += 1
        if inward_votes > outward_votes + 2:
            bmesh.ops.reverse_faces(bm_v, faces=[bm_v.faces[fi] for fi in idxs])
            flipped_any = True
    if flipped_any:
        bm_v.to_mesh(low.data)
    bm_v.free()
    low.data.update()


def make_game_mesh(scene, asset_id, high, out_dir, target_tris, tex_size, tidy=None, untangle=None, repaint=None):
    """Reduces `high`, bakes its colours and nooks into one texture, and writes both files. `tidy` may mend the reduced mesh
    before it is unwrapped, `untangle` its paint layout after, and `repaint` the baked colours."""
    pts = points_of(high)
    diag = max(float(np.linalg.norm(pts.max(axis=0) - pts.min(axis=0))), 0.5)
    low = high.copy()
    low.data = high.data.copy()
    low.name = asset_id
    scene.collection.objects.link(low)
    show_only(scene, high, low)

    bm = bmesh.new()
    bm.from_mesh(low.data)
    # Weld exact UV-seam duplicate vertices only; preserve Tripo's outward face winding
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=max(1e-5, diag * 0.00005))
    bm.to_mesh(low.data)
    bm.free()
    low.data.update()

    bpy.ops.object.select_all(action="DESELECT")
    low.select_set(True)
    bpy.context.view_layer.objects.active = low
    if asset_id in HULLS:
        hull = low.modifiers.new("Hull", "REMESH")
        cell, rounds = HULLS[asset_id]
        hull.mode, hull.voxel_size = "VOXEL", cell
        bpy.ops.object.modifier_apply(modifier=hull.name)
        even = low.modifiers.new("Even", "SMOOTH")
        even.factor, even.iterations = 0.5, rounds
        bpy.ops.object.modifier_apply(modifier=even.name)
    sound = is_sound(low)
    welded_tris = sum(len(p.vertices) - 2 for p in low.data.polygons)

    if welded_tris > target_tris:
        # On a model of a few centimetres the modifier runs out of digits and stops early: it works on one metre.
        size = float(np.ptp(points_of(low), axis=0).max())
        move_points(low, points_of(low) / size)
        mod = low.modifiers.new("Decimate", "DECIMATE")
        mod.decimate_type = "COLLAPSE"
        mod.ratio = max(0.0001, min(1.0, target_tris / float(welded_tris)))
        mod.use_collapse_triangulate = True
        bpy.ops.object.modifier_apply(modifier=mod.name)
        move_points(low, points_of(low) * size)

    # Clean degenerate/loose geometry and ensure every connected mesh island has outward-facing normals
    low.data.validate(verbose=False)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.delete_loose()
    bpy.ops.object.mode_set(mode="OBJECT")
    low.data.validate(verbose=False)
    if tidy:
        tidy(low)

    if not sound:
        look_outward(low, diag)

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.015)
    bpy.ops.object.mode_set(mode="OBJECT")
    low.data.validate(verbose=False)
    if untangle:
        untangle(low)

    # The normals the raw model came with no longer fit its reduced shape, and would win over what is worked out here.
    bpy.ops.mesh.customdata_custom_splitnormals_clear()
    low.data.polygons.foreach_set("use_smooth", [True] * len(low.data.polygons))
    low.data.update()
    if asset_id in HEWN:
        bpy.ops.object.shade_smooth_by_angle(angle=math.radians(48))
        level = low.modifiers.new("Level", "WEIGHTED_NORMAL")
        level.mode, level.weight, level.keep_sharp = "FACE_AREA", 50, True
        bpy.ops.object.modifier_apply(modifier=level.name)

    # Pass 1: Pure-matte diffuse albedo bake (High -> Low)
    albedo_img = bpy.data.images.new(f"{asset_id}_albedo", width=tex_size, height=tex_size, alpha=False)
    bake_mat = bpy.data.materials.new(f"{asset_id}_matte")
    nt = bake_mat.node_tree
    nt.nodes.clear()
    out_n = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Roughness"].default_value = 1.0
    bsdf.inputs["Metallic"].default_value = 0.0
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.0
    tex_n = nt.nodes.new("ShaderNodeTexImage")
    tex_n.image = albedo_img
    nt.links.new(tex_n.outputs["Color"], bsdf.inputs["Base Color"])
    nt.links.new(bsdf.outputs["BSDF"], out_n.inputs["Surface"])
    nt.nodes.active = tex_n
    low.data.materials.clear()
    low.data.materials.append(bake_mat)

    bpy.ops.object.select_all(action="DESELECT")
    high.select_set(True)
    low.select_set(True)
    bpy.context.view_layer.objects.active = low
    scene.render.bake.use_selected_to_active = True
    scene.render.bake.cage_extrusion = diag * 0.018
    scene.render.bake.max_ray_distance = diag * 0.08
    scene.render.bake.margin = 10
    scene.render.bake.use_pass_direct = False
    scene.render.bake.use_pass_indirect = False
    scene.render.bake.use_pass_color = True
    bpy.ops.object.bake(type="DIFFUSE")

    # Pass 2: Cycles raytraced AO on low-poly alone (hide HighPoly so it does not self-occlude!)
    show_only(scene, low)
    ao_img = bpy.data.images.new(f"{asset_id}_ao", width=tex_size, height=tex_size, alpha=False)
    ao_img.colorspace_settings.name = "Non-Color"
    ao_n = nt.nodes.new("ShaderNodeTexImage")
    ao_n.image = ao_img
    nt.nodes.active = ao_n
    bpy.ops.object.select_all(action="DESELECT")
    low.select_set(True)
    bpy.context.view_layer.objects.active = low
    scene.render.bake.use_selected_to_active = False
    scene.render.bake.margin = 10
    bpy.ops.object.bake(type="AO")

    alb_arr = np.array(albedo_img.pixels[:], dtype=np.float32).reshape((tex_size, tex_size, 4))
    ao_arr = np.array(ao_img.pixels[:], dtype=np.float32).reshape((tex_size, tex_size, 4))[:, :, 0]
    if asset_id in WATERY:
        baked = alb_arr[:, :, :3].any(axis=2)
        alb_arr[baked, :3] = watery(alb_arr[baked, :3])
    if repaint:
        repaint(low, high, alb_arr)
    rgba_arr = alb_arr.copy()
    rgba_arr[:, :, 3] = np.clip(ao_arr, 0.0, 1.0)

    os.makedirs(out_dir, exist_ok=True)
    out_png = os.path.join(out_dir, f"{asset_id}_rgba.png")
    save_img = bpy.data.images.new(os.path.basename(out_png), width=tex_size, height=tex_size, alpha=True)
    save_img.colorspace_settings.name = "sRGB"
    save_img.pixels.foreach_set(np.clip(rgba_arr, 0.0, 1.0).astype(np.float32).ravel())
    save_img.filepath_raw = out_png
    save_img.file_format = "PNG"
    save_img.save()

    # Pack RGB PNG into GLB so raylib-sys loads with zero JPEG warnings
    rgb_png_img = bpy.data.images.new(f"{asset_id}_rgb.png", width=tex_size, height=tex_size, alpha=False)
    rgb_png_img.colorspace_settings.name = "sRGB"
    rgb_arr = alb_arr.copy()
    rgb_arr[:, :, 3] = 1.0
    rgb_png_img.pixels.foreach_set(np.clip(rgb_arr, 0.0, 1.0).astype(np.float32).ravel())
    rgb_png_img.pack()
    tex_n.image = rgb_png_img
    nt.nodes.remove(ao_n)
    nt.nodes.active = tex_n

    out_glb = os.path.join(out_dir, f"{asset_id}.glb")
    bpy.ops.object.select_all(action="DESELECT")
    low.select_set(True)
    bpy.context.view_layer.objects.active = low
    bpy.ops.export_scene.gltf(
        filepath=out_glb,
        export_format="GLB",
        use_selection=True,
        export_image_format="AUTO",
    )

    pts2 = [low.matrix_world @ Vector(v) for v in low.bound_box]
    mn2 = Vector((min(p.x for p in pts2), min(p.y for p in pts2), min(p.z for p in pts2)))
    mx2 = Vector((max(p.x for p in pts2), max(p.y for p in pts2), max(p.z for p in pts2)))
    sz2 = mx2 - mn2
    final_tris = sum(len(p.vertices) - 2 for p in low.data.polygons)
    return {
        "id": asset_id,
        "verts": len(low.data.vertices),
        "tris": final_tris,
        "bounds_m": [round(sz2.x, 3), round(sz2.z, 3), round(sz2.y, 3)],
        "glb_bytes": os.path.getsize(out_glb),
        "png_bytes": os.path.getsize(out_png),
        "ao_mean": round(float(ao_arr.mean()), 3),
    }


def main():
    raw_args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser(description="Import & normalize Tripo GLB prop(s) for Elements.")
    ap.add_argument("--id", help="Single prop ID (e.g. 08_stone_bell)")
    ap.add_argument("--input", help="Path to raw Tripo .glb (single-prop mode)")
    ap.add_argument("--tris", type=int, default=4000, help="Target triangle budget (default: 4000)")
    ap.add_argument("--axis", choices=["x", "y", "z", "max_xz", "max"], default="y", help="Axis to normalize length on")
    ap.add_argument("--size", type=float, default=1.6, help="Target size in meters along --axis")
    ap.add_argument("--rot-y", type=float, default=0.0, help="Optional Y-up yaw rotation in degrees")
    ap.add_argument("--tex-size", type=int, default=1024, help="Baked RGBA texture size (default: 1024)")
    ap.add_argument("--batch-dir", help="Batch directory containing raw Chapter 1 Tripo GLBs")
    ap.add_argument("--only", help="Numbers of the models to take from --batch-dir, e.g. 29,30 (default: all)")
    ap.add_argument("--out-dir", default=DEFAULT_PROPS_DIR, help="Output directory (default: assets/scene/props)")
    args = ap.parse_args(raw_args)

    if args.batch_dir:
        only = args.only.split(",") if args.only else None
        jobs = []
        for asset_id, candidates, tris, axis, length, rot_y in CH1_BATCH_SPECS:
            if only and asset_id.split("_")[0] not in only:
                continue
            src = next((p for p in (os.path.join(args.batch_dir, c) for c in candidates) if os.path.exists(p)), None)
            if src:
                jobs.append((asset_id, src, args.out_dir, tris, axis, length, rot_y, dots_along(asset_id, args.tex_size)))
            else:
                print(f"SKIP {asset_id}: not found in {args.batch_dir}", flush=True)
    elif args.id and args.input:
        jobs = [(args.id, args.input, args.out_dir, args.tris, args.axis, args.size, args.rot_y, args.tex_size)]
    else:
        ap.error("Specify either (--id AND --input) for single-prop import, or --batch-dir for batch import.")

    results = []
    for job in jobs:
        for info in process_one(*job):
            results.append(info)
            at = f" at={info['at_m']}" if "at_m" in info else ""
            print(f"IMPORTED {info['id']}: tris={info['tris']} bounds={info['bounds_m']}{at} glb={info['glb_bytes']}B png={info['png_bytes']}B ao_mean={info['ao_mean']}", flush=True)

    print("SUMMARY_JSON " + json.dumps(results), flush=True)


if __name__ == "__main__":
    main()
