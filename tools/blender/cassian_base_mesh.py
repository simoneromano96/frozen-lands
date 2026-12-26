#!/usr/bin/env python3
"""Generate a realistic, anatomically sculpted 3D base mesh of Cassian in Blender.

Built for Blender 5.3.1 (compatible with 4.x/5.x).
Runs both directly inside Blender's Scripting workspace and headlessly via CLI:

    blender --background --python tools/blender/cassian_base_mesh.py -- \\
        --save tools/blender/output/cassian_base.blend \\
        --render-dir tools/blender/output \\
        --samples 48 --height 1440

Pipeline:
    - Base anatomy: `assets/cassian_body.npz` — a CC0 MakeHuman/MPFB sculpted athletic male body
      (13,380 verts / 13,378 quads, 1.86 m, feet on Z=0) generated offline with
      `tools/blender/generate_base_body_mpfb.py` (MPFB extension not needed at runtime).
      Includes clean realistic ears, eyelids, hands, feet, nails, lips, and V-taper anatomy.
    - Procedural detail added here: pale blue-grey eyes, eyelashes/lash line, auburn hair curves
      (9k+ strands sampled from the scalp mask with shell-following clump flow), eyebrow hairs,
      light stubble, fingernail/toenail materials, and a weathered Nordic skin shader with SSS,
      pores, freckles, flush, stubble shading, areola tint, lips, and the cobalt woad slash
      under his LEFT eye (+X, viewer's right when facing forward).

Coordinate convention:
    +Z up, character faces -Y (standard Blender Front Orthographic view).
    X = 0 midline; +X is Cassian's LEFT side (viewer's RIGHT in Front view).
    Bare feet rest cleanly on Z = 0.000.
"""

from __future__ import annotations

import argparse
import math
import os
import sys
from typing import Sequence

import addon_utils
import bmesh
import bpy
import numpy as np
from mathutils import Vector


# ---------------------------------------------------------------------------
# 1. CLI & LANDMARK CONSTANTS (1.86 m athletic heroic male, ~7.8 heads)
# ---------------------------------------------------------------------------

TOTAL_HEIGHT = 1.860
TARGET_CENTER_Z = 0.94

# Measured eye socket landmarks on assets/cassian_body.npz
EYE_X = 0.0335
EYE_Y = -0.1342
EYE_Z = 1.7495
EYE_R = 0.0118

# Head shell used for hair volume projection
HEAD_C = np.array([0.0, -0.040, 1.775], dtype=np.float32)
HEAD_R = np.array([0.082, 0.125, 0.100], dtype=np.float32)

BODY_ASSET = os.path.join(os.path.dirname(os.path.abspath(__file__)), "assets", "cassian_body.npz")


def parse_args() -> argparse.Namespace:
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []

    parser = argparse.ArgumentParser(description="Build Cassian realistic 3D base mesh in Blender.")
    parser.add_argument("--save", type=str, default="", help="Optional path to save .blend file.")
    parser.add_argument("--render-dir", type=str, default="", help="Optional directory to render PNG views.")
    parser.add_argument("--samples", type=int, default=32, help="Cycles render samples.")
    parser.add_argument("--height", type=int, default=1200, help="Output image height in pixels.")
    parser.add_argument("--body-asset", type=str, default=BODY_ASSET, help="Path to cassian_body.npz.")
    parser.add_argument("--gpu", action="store_true", help="Try OPTIX/CUDA GPU rendering (default: CPU).")
    return parser.parse_args(argv)


# ---------------------------------------------------------------------------
# 2. SCENE, ENGINE & COLLECTION HELPERS
# ---------------------------------------------------------------------------

def ensure_node_tree(datablock) -> bpy.types.NodeTree:
    """Safely enable/retrieve node tree without Blender 5.x deprecation warnings."""
    if bpy.app.version < (5, 0, 0) and hasattr(datablock, "use_nodes"):
        datablock.use_nodes = True
    return datablock.node_tree


def configure_scene(samples: int, use_gpu: bool = False) -> bpy.types.Scene:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene

    try:
        addon_utils.enable("cycles", default_set=False, persistent=False)
    except Exception:
        pass

    engine_items = {e.identifier for e in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items}
    try:
        scene.render.engine = "CYCLES"
        scene.cycles.device = "CPU"
        scene.cycles.samples = samples
        scene.cycles.use_adaptive_sampling = True
        scene.cycles.adaptive_threshold = 0.02
        scene.cycles.use_denoising = True
        scene.cycles.max_bounces = 6
        scene.cycles.diffuse_bounces = 3
        scene.cycles.glossy_bounces = 3
        scene.cycles.transmission_bounces = 2
        scene.cycles.transparent_max_bounces = 4
        # Optional GPU (OPTIX/CUDA) rendering; CPU by default for fast cold starts.
        try:
            addon = bpy.context.preferences.addons.get("cycles") if use_gpu else None
            if addon is not None:
                cp = addon.preferences
                selected_type = None
                for backend in ("OPTIX", "CUDA"):
                    try:
                        cp.compute_device_type = backend
                        cp.get_devices()
                        gpus = [d for d in cp.devices if d.type == backend]
                        if gpus:
                            for d in cp.devices:
                                d.use = d.type == backend
                            selected_type = backend
                            break
                    except Exception:
                        continue
                if selected_type is not None:
                    scene.cycles.device = "GPU"
                    try:
                        scene.cycles.denoiser = "OPTIX" if selected_type == "OPTIX" else "OPENIMAGEDENOISE"
                    except Exception:
                        pass
        except Exception:
            scene.cycles.device = "CPU"
    except Exception:
        scene.render.engine = "BLENDER_EEVEE" if "BLENDER_EEVEE" in engine_items else next(iter(engine_items))

    try:
        vt_items = [i.identifier for i in scene.view_settings.bl_rna.properties["view_transform"].enum_items]
        for preferred in ("AgX", "Filmic", "Standard"):
            if preferred in vt_items:
                scene.view_settings.view_transform = preferred
                break
        scene.view_settings.exposure = -0.22
        for look in ("AgX - Medium High Contrast", "Medium High Contrast"):
            try:
                scene.view_settings.look = look
                break
            except Exception:
                pass
    except Exception:
        pass

    world = bpy.data.worlds.new("Cassian_Studio_World")
    scene.world = world
    wtree = ensure_node_tree(world)
    bg = wtree.nodes.get("Background")
    if bg:
        bg.inputs[0].default_value = (0.20, 0.21, 0.23, 1.0)
        bg.inputs[1].default_value = 0.22

    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    return scene


def make_collection(scene: bpy.types.Scene, name: str) -> bpy.types.Collection:
    col = bpy.data.collections.new(name)
    scene.collection.children.link(col)
    return col


def link_only(obj: bpy.types.Object, col: bpy.types.Collection) -> None:
    for c in list(obj.users_collection):
        c.objects.unlink(obj)
    col.objects.link(obj)


def smooth_step(edge0: float, edge1: float, x: float) -> float:
    t = max(0.0, min(1.0, (x - edge0) / (edge1 - edge0 + 1e-12)))
    return t * t * (3.0 - 2.0 * t)


# ---------------------------------------------------------------------------
# 3. BASE BODY (MAKEHUMAN / MPFB SCULPTED CC0 ASSET)
# ---------------------------------------------------------------------------

def build_base_body(
    col: bpy.types.Collection,
    mat_skin: bpy.types.Material,
    mat_nail: bpy.types.Material,
    asset_path: str,
):
    if not os.path.exists(asset_path):
        raise FileNotFoundError(
            f"Missing base body asset: {asset_path}. Run tools/blender/generate_base_body_mpfb.py (needs MPFB)."
        )
    data = np.load(asset_path)
    verts = data["verts"].astype(np.float32)
    faces = data["faces"].astype(np.int32)
    me = bpy.data.meshes.new("Cassian_Body")
    me.from_pydata([tuple(map(float, v)) for v in verts], [], [tuple(map(int, f)) for f in faces])
    me.update()
    for p in me.polygons:
        p.use_smooth = True
    body = bpy.data.objects.new("Cassian_Body", me)
    col.objects.link(body)
    me.materials.append(mat_skin)
    me.materials.append(mat_nail)

    nail_mask = data["fingernails"] | data["toenails"]
    for p in me.polygons:
        vs = p.vertices
        if sum(1 for v in vs if nail_mask[v]) >= max(1, len(vs) - 1):
            p.material_index = 1

    masks = {k: data[k].astype(bool) for k in ("scalp", "lips", "fingernails", "toenails", "nipple", "nippleTip", "ears")}
    # Smooth vertex normals (used for cap offset & scalp root normals)
    vn = np.zeros_like(verts)
    for f in faces:
        p0, p1, p2 = verts[f[0]], verts[f[1]], verts[f[2]]
        n = np.cross(p1 - p0, p2 - p0)
        for vi in f:
            vn[vi] += n
    vn /= (np.linalg.norm(vn, axis=1, keepdims=True) + 1e-12)
    return body, {"verts": verts, "faces": faces, "normals": vn, **masks}


# ---------------------------------------------------------------------------
# 4. CURVE & RAYCAST HELPERS (LASHES, BROWS, STUBBLE, HAIR)
# ---------------------------------------------------------------------------

def bm_to_object(bm: bmesh.types.BMesh, name: str, col: bpy.types.Collection) -> bpy.types.Object:
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    col.objects.link(obj)
    for p in mesh.polygons:
        p.use_smooth = True
    return obj


def build_curves_object(
    name: str,
    strands: list[tuple[list[tuple[float, float, float]], list[float]]],
    col: bpy.types.Collection,
    mat: bpy.types.Material,
) -> bpy.types.Object:
    c = bpy.data.hair_curves.new(name)
    counts = [len(pts) for pts, _ in strands]
    c.add_curves(counts)
    idx = 0
    for pts, radii in strands:
        for p, r in zip(pts, radii):
            c.points[idx].position = (float(p[0]), float(p[1]), float(p[2]))
            c.points[idx].radius = float(r)
            idx += 1
    try:
        c.set_types(type="CATMULL_ROM", indices=tuple(range(len(strands))))
    except Exception:
        try:
            c.set_types(type="CATMULL_ROM")
        except Exception:
            pass
    obj = bpy.data.objects.new(name, c)
    col.objects.link(obj)
    c.materials.append(mat)
    return obj


def _raycast(body: bpy.types.Object, origin: Vector, direction: Vector):
    ok, loc, normal, _ = body.ray_cast(origin, direction)
    if not ok:
        return None
    return loc.copy(), normal.copy()


def _raycast_front(body: bpy.types.Object, x: float, z: float):
    return _raycast(body, Vector((x, -0.6, z)), Vector((0.0, 1.0, 0.0)))


# ---------------------------------------------------------------------------
# 5. EYES, LASHES & LASH LINE
# ---------------------------------------------------------------------------

def build_eyes_and_lashes(
    col: bpy.types.Collection,
    mat_eye: bpy.types.Material,
    mat_lash: bpy.types.Material,
) -> list[bpy.types.Object]:
    objs: list[bpy.types.Object] = []
    upper_lash_data: list[tuple[list[tuple[float, float, float]], list[float]]] = []
    lower_lash_data: list[tuple[list[tuple[float, float, float]], list[float]]] = []
    lashline_data: list[tuple[list[tuple[float, float, float]], list[float]]] = []

    def margin_point(side: float, u: float, is_upper: bool) -> Vector:
        x_local = -side * 0.0122 + side * 0.0244 * u
        z_corner = 1.7480 + (u - 0.5) * 0.0006
        s = max(0.0, math.sin(math.pi * (u ** (0.90 if is_upper else 0.95))))
        if is_upper:
            z = z_corner + 0.0052 * (s ** 0.80)
        else:
            z = z_corner - 0.0048 * (s ** 0.85)
        y = -0.1500 - 0.0070 * math.sin(math.pi * u) + 0.0055 * (u * u)
        return Vector((side * EYE_X + x_local, y, z))

    for side_name, side in (("R", -1.0), ("L", 1.0)):
        eye_center = Vector((side * EYE_X, EYE_Y, EYE_Z))
        bm = bmesh.new()
        bmesh.ops.create_uvsphere(bm, u_segments=48, v_segments=32, radius=EYE_R)
        eye = bm_to_object(bm, f"Cassian_Eye_{side_name}", col)
        eye.location = eye_center
        eye.data.materials.append(mat_eye)
        objs.append(eye)

        # Dark upper lash line hugging the eyelid margin
        line_pts, line_rad = [], []
        for k in range(28):
            u = k / 27.0
            p = margin_point(side, u, True) + Vector((0.0, -0.0010, 0.0001))
            line_pts.append((p.x, p.y, p.z))
            line_rad.append(0.00036 + 0.00022 * math.sin(math.pi * u))
        lashline_data.append((line_pts, line_rad))

        # Upper lashes
        for k in range(48):
            u = 0.06 + 0.88 * (k / 47.0)
            root = margin_point(side, u, True) + Vector((0.0, -0.0006, 0.0))
            out_amt = (u - 0.45) * 0.45 + 0.10
            length = 0.0058 + 0.0032 * (max(0.0, math.sin(math.pi * u)) ** 0.8) + 0.0012 * u
            d0 = Vector((side * out_amt, -0.88, 0.30 + 0.25 * math.sin(math.pi * u))).normalized()
            up = Vector((0.0, 0.0, 1.0))
            pts = [
                root,
                root + d0 * (0.42 * length) + up * (0.06 * length),
                root + d0 * (0.76 * length) + up * (0.30 * length) + Vector((side * 0.12 * length, 0.0, 0.0)),
                root + d0 * (0.98 * length) + up * (0.62 * length) + Vector((side * 0.18 * length, 0.0, 0.0)),
            ]
            r0 = 0.00034
            upper_lash_data.append(([(p.x, p.y, p.z) for p in pts], [r0, r0 * 0.85, r0 * 0.55, r0 * 0.16]))

        # Lower lashes
        for k in range(22):
            u = 0.10 + 0.80 * (k / 21.0)
            root = margin_point(side, u, False) + Vector((0.0, -0.0005, -0.0002))
            length = 0.0024 + 0.0014 * max(0.0, math.sin(math.pi * u))
            d0 = Vector((side * (u - 0.5) * 0.35, -0.92, -0.28)).normalized()
            pts = [
                root,
                root + d0 * (0.55 * length),
                root + d0 * length + Vector((0.0, 0.0, -0.22 * length)),
            ]
            r0 = 0.00025
            lower_lash_data.append(([(p.x, p.y, p.z) for p in pts], [r0, r0 * 0.7, r0 * 0.18]))

    objs.append(build_curves_object("Cassian_LashLine", lashline_data, col, mat_lash))
    objs.append(build_curves_object("Cassian_Lashes_Upper", upper_lash_data, col, mat_lash))
    objs.append(build_curves_object("Cassian_Lashes_Lower", lower_lash_data, col, mat_lash))
    return objs


# ---------------------------------------------------------------------------
# 6. EYEBROWS & LIGHT STUBBLE
# ---------------------------------------------------------------------------

def build_eyebrows(
    col: bpy.types.Collection,
    body: bpy.types.Object,
    mat_brow: bpy.types.Material,
) -> bpy.types.Object:
    rng = np.random.default_rng(21)
    strands: list[tuple[list[tuple[float, float, float]], list[float]]] = []

    def bez(t, p0, p1, p2, p3):
        u = 1.0 - t
        return p0 * (u ** 3) + p1 * (3 * u * u * t) + p2 * (3 * u * t * t) + p3 * (t ** 3)

    def bez_tan(t, p0, p1, p2, p3):
        u = 1.0 - t
        return (p1 - p0) * (3 * u * u) + (p2 - p1) * (6 * u * t) + (p3 - p2) * (3 * t * t)

    for side in (-1.0, 1.0):
        p0 = Vector((side * 0.0115, 1.7538, 0.0))
        p1 = Vector((side * 0.0240, 1.7594, 0.0))
        p2 = Vector((side * 0.0395, 1.7599, 0.0))
        p3 = Vector((side * 0.0535, 1.7554, 0.0))

        def add_brow_hair(t: float, z_off: float, length_scale: float = 1.0):
            base = bez(t, p0, p1, p2, p3)
            x = base.x + rng.normal(0.0, 0.0007)
            z = base.y + z_off
            hit = _raycast_front(body, x, z)
            if hit is None:
                return
            loc, n = hit
            if loc.y > -0.105:
                return
            root = loc + n * 0.00035
            tangent = bez_tan(t, p0, p1, p2, p3)
            tangent.z = 0.0
            if tangent.length < 1e-6:
                return
            tangent.normalize()
            vb = 0.22 * (1.0 - t) ** 2 - 0.10 * t ** 2 + 0.03 * math.sin(math.pi * t)
            dir_xz = Vector((tangent.x, 0.0, tangent.z + vb)).normalized()
            d = Vector((dir_xz.x, -0.10, dir_xz.z))
            d = (d + n * 0.16).normalized()
            length = (0.0056 + 0.0028 * (max(0.0, math.sin(math.pi * t)) ** 0.5) + rng.normal(0.0, 0.0008)) * length_scale
            length = max(0.0030, length)
            p_a = root + d * (0.45 * length) + n * 0.0003
            p_b = root + d * (0.80 * length) + n * 0.0007 + Vector((0.0, 0.0, 0.0003))
            p_c = root + d * length + n * 0.0009 + Vector((0.0, 0.0, 0.0005))
            r0 = rng.uniform(0.00022, 0.00032)
            strands.append((
                [(root.x, root.y, root.z), (p_a.x, p_a.y, p_a.z), (p_b.x, p_b.y, p_b.z), (p_c.x, p_c.y, p_c.z)],
                [r0, r0 * 0.9, r0 * 0.6, r0 * 0.16],
            ))

        for _ in range(390):
            t = float(rng.beta(1.25, 1.45))
            half_w = 0.0032 + 0.0015 * math.sin(math.pi * (t ** 0.8)) - 0.0018 * (t ** 1.5)
            half_w = max(0.0013, half_w)
            z_off = float(np.clip(rng.normal(0.0, half_w * 0.55), -half_w, half_w))
            add_brow_hair(t, z_off)
        for _ in range(130):
            t = float(rng.uniform(0.0, 1.0))
            half_w = max(0.0013, 0.0032 + 0.0015 * math.sin(math.pi * (t ** 0.8)) - 0.0018 * (t ** 1.5))
            z_off = float(rng.choice([-1.0, 1.0]) * rng.uniform(0.5, 1.05) * half_w)
            add_brow_hair(t, z_off, length_scale=0.72)

    return build_curves_object("Cassian_Eyebrows", strands, col, mat_brow)


def build_stubble(
    col: bpy.types.Collection,
    body: bpy.types.Object,
    mat_stubble: bpy.types.Material,
) -> bpy.types.Object:
    rng = np.random.default_rng(33)
    strands: list[tuple[list[tuple[float, float, float]], list[float]]] = []
    lips_cx, lips_cz = 0.0, 1.6770

    def add_hair(loc: Vector, n: Vector, length: float):
        root = loc + n * 0.00014
        down = Vector((rng.normal(0.0, 0.18), 0.0, -0.85))
        d = (n * 0.50 + down * 0.62).normalized()
        p1 = root + d * (0.55 * length) + n * 0.00012
        p2 = root + d * length + n * 0.00020
        r0 = rng.uniform(0.00011, 0.00017)
        strands.append((
            [(root.x, root.y, root.z), (p1.x, p1.y, p1.z), (p2.x, p2.y, p2.z)],
            [r0, r0 * 0.8, r0 * 0.22],
        ))

    def lips_excluded(x: float, z: float) -> bool:
        return (x / 0.034) ** 2 + ((z - lips_cz) / 0.015) ** 2 < 1.0

    # Front light stubble: chin, jaw, mustache, lower cheeks
    for _ in range(3600):
        x = rng.uniform(-0.072, 0.072)
        z = rng.uniform(1.612, 1.700)
        ax = abs(x)
        if lips_excluded(x, z):
            continue
        if z > 1.690 and ax > 0.036:
            continue
        if z > 1.678 and ax > 0.050:
            continue
        hit = _raycast_front(body, x, z)
        if hit is None:
            continue
        loc, n = hit
        if loc.y > -0.080 or loc.z < 1.610:
            continue
        prob = 0.80
        if z < 1.632:
            prob = 0.45
        elif z > 1.662:
            prob = max(0.0, 1.0 - (z - 1.662) / 0.036)
        if rng.random() > prob:
            continue
        add_hair(loc, n, rng.uniform(0.0009, 0.0017))

    # Sideburns / jaw sides
    for side in (-1.0, 1.0):
        for _ in range(420):
            y = rng.uniform(-0.130, -0.030)
            z = rng.uniform(1.634, 1.712)
            hit = _raycast(body, Vector((side * 0.35, y, z)), Vector((-side, 0.0, 0.0)))
            if hit is None:
                continue
            loc, n = hit
            if loc.x * side < 0.038 or loc.z < 1.630:
                continue
            if z > 1.698 and y > -0.075:
                continue
            add_hair(loc, n, rng.uniform(0.0008, 0.0015))

    return build_curves_object("Cassian_Stubble", strands, col, mat_stubble)


# ---------------------------------------------------------------------------
# 7. TOUSLED COPPER-RED / AUBURN HAIR (SCALP-FACE SAMPLED, SHELL FLOW)
# ---------------------------------------------------------------------------

def build_hair(
    col: bpy.types.Collection,
    body: bpy.types.Object,
    body_data: dict,
    mat_main: bpy.types.Material,
    mat_dark: bpy.types.Material,
    mat_hi: bpy.types.Material,
    mat_scalp: bpy.types.Material,
) -> list[bpy.types.Object]:
    objs: list[bpy.types.Object] = []
    verts = body_data["verts"]
    faces = body_data["faces"]
    vnormals = body_data["normals"]
    scalp_mask = body_data["scalp"]
    head_c = HEAD_C
    head_r = HEAD_R

    # Scalp faces (all vertices in scalp mask) for root sampling and dark cap
    scalp_faces = np.array([f for f in faces if all(scalp_mask[i] for i in f)], dtype=np.int32)
    fv = verts[scalp_faces]
    tri_area = 0.5 * np.linalg.norm(np.cross(fv[:, 1] - fv[:, 0], fv[:, 2] - fv[:, 0]), axis=1)
    face_probs = tri_area / tri_area.sum()

    # 1. Dark scalp shell hugging the actual scalp faces under the strands
    used = np.unique(scalp_faces)
    remap = -np.ones(len(verts), dtype=np.int32)
    remap[used] = np.arange(len(used), dtype=np.int32)
    cap_verts = verts[used] + vnormals[used] * 0.0011
    cap_faces = remap[scalp_faces]
    cap_me = bpy.data.meshes.new("Cassian_Scalp_Cap")
    cap_me.from_pydata([tuple(map(float, v)) for v in cap_verts], [], [tuple(map(int, f)) for f in cap_faces])
    cap_me.update()
    for p in cap_me.polygons:
        p.use_smooth = True
    cap_me.materials.append(mat_scalp)
    cap = bpy.data.objects.new("Cassian_Scalp_Cap", cap_me)
    col.objects.link(cap)
    objs.append(cap)

    def sample_roots(count: int, seed: int) -> list[tuple[Vector, Vector]]:
        r = np.random.default_rng(seed)
        out: list[tuple[Vector, Vector]] = []
        # Extra fringe roots on the forehead below the MakeHuman scalp mask (lower natural hairline)
        n_front = int(count * 0.26)
        attempts = 0
        while len(out) < n_front and attempts < n_front * 12:
            attempts += 1
            x = float(r.uniform(-0.064, 0.064))
            ax = abs(x)
            zmin = 1.812 - 0.45 * max(0.0, ax - 0.015) + 0.0025 * math.sin(ax * 135.0)
            z = float(r.uniform(zmin, 1.852))
            hit = _raycast_front(body, x, z)
            if hit is None:
                continue
            loc, n = hit
            if loc.y > -0.10 or n.y > -0.08:
                continue
            if z < zmin:
                continue
            out.append((loc, n))
        # Remaining roots sampled area-weighted on the scalp mask faces
        fids = r.choice(len(scalp_faces), size=count - len(out), p=face_probs)
        for fid in fids:
            f = scalp_faces[int(fid)]
            if r.random() < 0.5:
                a, b, c = int(f[0]), int(f[1]), int(f[2])
            else:
                a, b, c = int(f[0]), int(f[2]), int(f[3])
            r1, r2 = float(r.random()), float(r.random())
            s = math.sqrt(r1)
            wa, wb, wc = 1.0 - s, s * (1.0 - r2), s * r2
            pos = verts[a] * wa + verts[b] * wb + verts[c] * wc
            nrm = vnormals[a] * wa + vnormals[b] * wb + vnormals[c] * wc
            nrm /= (np.linalg.norm(nrm) + 1e-9)
            out.append((Vector((float(pos[0]), float(pos[1]), float(pos[2]))),
                        Vector((float(nrm[0]), float(nrm[1]), float(nrm[2])))))
        return out

    def classify_region(p: Vector) -> str:
        x, y, z = p.x, p.y, p.z
        y_rel = y - float(head_c[1])
        if y_rel > 0.028:
            return "back" if z > 1.715 else "nape"
        if abs(x) > 0.050 and y_rel < 0.015:
            return "side"
        if y_rel < -0.025 and z < 1.835:
            return "front"
        if abs(x) > 0.046 or z < 1.790:
            return "side"
        return "top"

    def region_length(region: str, r: np.random.Generator) -> float:
        if region == "top":
            return float(r.uniform(0.066, 0.094))
        if region == "front":
            return float(r.uniform(0.060, 0.088))
        if region == "side":
            return float(r.uniform(0.034, 0.056))
        if region == "back":
            return float(r.uniform(0.046, 0.066))
        return float(r.uniform(0.028, 0.044))

    def region_volume(region: str) -> float:
        if region == "top":
            return 0.092
        if region == "front":
            return 0.074
        if region == "side":
            return 0.052
        if region == "back":
            return 0.060
        return 0.034

    def flow_dir(p: np.ndarray, region: str, yaw: float) -> np.ndarray:
        x = float(p[0])
        if region == "top":
            v = np.array([0.30, 0.86, 0.02])
        elif region == "front":
            v = np.array([0.55, 0.55, 0.14])
        elif region == "side":
            s = 1.0 if x >= 0.0 else -1.0
            v = np.array([s * 0.05, 0.62, -0.62])
        elif region == "back":
            s = 1.0 if x >= 0.0 else -1.0
            v = np.array([s * 0.10, 0.28, -0.92])
        else:
            v = np.array([x * 1.5, 0.08, -0.98])
        ca, sa = math.cos(yaw), math.sin(yaw)
        v = np.array([v[0] * ca - v[1] * sa, v[0] * sa + v[1] * ca, v[2]])
        return v / (np.linalg.norm(v) + 1e-9)

    def trace_guide(root: Vector, length: float, region: str, params: dict, n_pts: int = 10):
        q = (np.array([root.x, root.y, root.z], dtype=np.float32) - head_c) / head_r
        e0 = float(np.linalg.norm(q))
        q /= (e0 + 1e-9)
        vol = params["vol"]
        flick = params["flick"]
        phase, freq, amp = params["phase"], params["freq"], params["amp"]
        yaw = params["yaw"]
        step_len = length / (n_pts - 1)
        qs, es = [], []
        for i in range(n_pts):
            t = i / (n_pts - 1)
            if i > 0:
                p_prev = head_c + q * head_r * (e0 + vol * 0.5)
                n_world = q / head_r
                n_world /= (np.linalg.norm(n_world) + 1e-9)
                f = flow_dir(p_prev, region, yaw)
                ft = f - n_world * float(np.dot(f, n_world))
                ln = float(np.linalg.norm(ft))
                if ln < 1e-5:
                    ft = np.array([0.0, 1.0, 0.0], dtype=np.float32)
                else:
                    ft /= ln
                side = np.cross(n_world, ft)
                sl = float(np.linalg.norm(side))
                if sl < 1e-5:
                    side = np.array([1.0, 0.0, 0.0], dtype=np.float32)
                else:
                    side /= sl
                wave = math.sin(phase + t * freq) * amp
                dir_w = ft + side * wave
                dir_w /= (np.linalg.norm(dir_w) + 1e-9)
                q = q + (dir_w * step_len) / head_r
                q /= (np.linalg.norm(q) + 1e-9)
            rise = smooth_step(0.0, 0.30, t)
            e = e0 + vol * rise * (1.0 - params["taper"] * t * t) + flick * (t ** 3)
            qs.append(q.copy())
            es.append(e)
        pts = head_c[None, :] + np.stack(qs) * head_r[None, :] * np.array(es, dtype=np.float32)[:, None]
        return pts.astype(np.float32), np.stack(qs).astype(np.float32), np.array(es, dtype=np.float32)

    # 2. Guide strands
    n_guides = 300
    guide_roots = sample_roots(n_guides, 101)
    guide_data = []
    for i, (root, n) in enumerate(guide_roots):
        region = classify_region(root)
        r = np.random.default_rng(500 + i)
        yaw_sigma = 0.19 if region == "front" else (0.14 if region in ("top",) else 0.09)
        taper = float(r.uniform(0.35, 0.62)) if region == "front" else float(r.uniform(0.10, 0.24))
        yaw_bias = 0.16 if region in ("top", "front") else 0.0
        params = {
            "yaw": float(r.normal(yaw_bias, yaw_sigma)),
            "phase": float(r.uniform(0.0, 2 * math.pi)),
            "freq": float(r.uniform(2.4, 5.0)),
            "amp": float(r.uniform(0.05, 0.17)),
            "vol": float(region_volume(region) * r.uniform(0.80, 1.20)),
            "flick": float(r.uniform(0.0, 0.012) if region == "front" else r.uniform(0.0, 0.030)),
            "taper": taper,
        }
        length = region_length(region, r)
        pts, qs, es = trace_guide(root, length, region, params)
        guide_data.append((pts, qs, es))
    guide_pts = np.stack([g[0] for g in guide_data])
    guide_qs = np.stack([g[1] for g in guide_data])
    guide_es = np.stack([g[2] for g in guide_data])
    guide_roots_arr = guide_pts[:, 0, :]

    # 3. Clumped child strands
    n_children = 13000
    child_roots = sample_roots(n_children, 202)
    main_strands: list[tuple[list[tuple[float, float, float]], list[float]]] = []
    dark_strands: list[tuple[list[tuple[float, float, float]], list[float]]] = []
    hi_strands: list[tuple[list[tuple[float, float, float]], list[float]]] = []
    t_param = np.linspace(0.0, 1.0, 10, dtype=np.float32)[:, None]
    for idx, (root, n) in enumerate(child_roots):
        r = np.random.default_rng(1000 + idx)
        root_arr = np.array([root.x, root.y, root.z], dtype=np.float32)
        dists = np.linalg.norm(guide_roots_arr - root_arr[None, :], axis=1)
        gi = int(np.argmin(dists))
        gq = guide_qs[gi]
        ge = guide_es[gi]
        qc_raw = (root_arr - head_c) / head_r
        e_c0 = float(np.linalg.norm(qc_raw))
        qc = qc_raw / (e_c0 + 1e-9)
        off = qc - gq[0]
        q_path = gq + off[None, :] * ((1.0 - t_param) ** 1.8)
        wig = r.normal(0.0, 1.0, size=(3,)).astype(np.float32)
        wig_t = wig - gq[0] * float(np.dot(wig, gq[0]))
        wl = float(np.linalg.norm(wig_t))
        if wl > 1e-5:
            wig_t /= wl
            q_path = q_path + (np.sin(t_param * math.pi) * 0.0045) * wig_t[None, :]
        q_path /= np.linalg.norm(q_path, axis=1, keepdims=True)
        e_path = ge + (e_c0 - float(ge[0]))
        pts = head_c[None, :] + q_path * head_r[None, :] * e_path[:, None]
        root_r = float(r.uniform(0.00050, 0.00080))
        radii = (root_r * (1.0 - 0.82 * (t_param[:, 0] ** 1.4)) + 0.00006).tolist()
        entry = ([(float(p[0]), float(p[1]), float(p[2])) for p in pts], radii)
        pick = r.random()
        if pick < 0.58:
            main_strands.append(entry)
        elif pick < 0.88:
            dark_strands.append(entry)
        else:
            hi_strands.append(entry)

    # 4. A few loose tousled flyaway strands (still hugging the hair volume)
    fly_roots = sample_roots(55, 303)
    for idx, (root, n) in enumerate(fly_roots):
        region = classify_region(root)
        r = np.random.default_rng(3000 + idx)
        params = {
            "yaw": float(r.normal(0.0, 0.22)),
            "phase": float(r.uniform(0.0, 2 * math.pi)),
            "freq": float(r.uniform(3.0, 5.5)),
            "amp": float(r.uniform(0.12, 0.26)),
            "vol": float(region_volume(region) * r.uniform(1.05, 1.30)),
            "flick": float(r.uniform(0.010, 0.040)),
            "taper": float(r.uniform(0.05, 0.15)),
        }
        length = region_length(region, r) * float(r.uniform(0.88, 1.04))
        pts, _, _ = trace_guide(root, length, region, params)
        root_r = float(r.uniform(0.00042, 0.00062))
        radii = [root_r * (1.0 - 0.85 * ((i / 9.0) ** 1.4)) + 0.00005 for i in range(10)]
        hi_strands.append(([(float(p[0]), float(p[1]), float(p[2])) for p in pts], radii))

    objs.append(build_curves_object("Cassian_Hair_Main", main_strands, col, mat_main))
    objs.append(build_curves_object("Cassian_Hair_Dark", dark_strands, col, mat_dark))
    objs.append(build_curves_object("Cassian_Hair_Highlights", hi_strands, col, mat_hi))
    return objs


# ---------------------------------------------------------------------------
# 8. REALISTIC PROCEDURAL MATERIALS (SKIN, EYES, HAIR, NAILS)
# ---------------------------------------------------------------------------

def _math_node(nt: bpy.types.NodeTree, op: str, a=None, b=None, c=None, loc=(0, 0), clamp: bool = False):
    n = nt.nodes.new("ShaderNodeMath")
    n.operation = op
    n.location = loc
    n.use_clamp = clamp
    if a is not None:
        if isinstance(a, (int, float)):
            n.inputs[0].default_value = a
        else:
            nt.links.new(a, n.inputs[0])
    if b is not None:
        if isinstance(b, (int, float)):
            n.inputs[1].default_value = b
        else:
            nt.links.new(b, n.inputs[1])
    if c is not None and len(n.inputs) > 2:
        if isinstance(c, (int, float)):
            n.inputs[2].default_value = c
        else:
            nt.links.new(c, n.inputs[2])
    return n.outputs[0]


def _smoothstep_mask(nt, val, center: float, width: float, loc=(0, 0)):
    diff = _math_node(nt, "SUBTRACT", val, center, loc=(loc[0], loc[1]))
    ad = _math_node(nt, "ABSOLUTE", diff, loc=(loc[0] + 120, loc[1]))
    mr = nt.nodes.new("ShaderNodeMapRange")
    mr.interpolation_type = "SMOOTHERSTEP"
    mr.clamp = True
    mr.location = (loc[0] + 240, loc[1])
    mr.inputs["From Min"].default_value = width * 0.45
    mr.inputs["From Max"].default_value = width
    mr.inputs["To Min"].default_value = 1.0
    mr.inputs["To Max"].default_value = 0.0
    nt.links.new(ad, mr.inputs["Value"])
    return mr.outputs["Result"]


def _box_mask(nt, val, vmin: float, vmax: float, feather: float, loc=(0, 0)):
    up = nt.nodes.new("ShaderNodeMapRange")
    up.interpolation_type = "SMOOTHERSTEP"
    up.clamp = True
    up.location = (loc[0], loc[1])
    up.inputs["From Min"].default_value = vmin - feather
    up.inputs["From Max"].default_value = vmin + feather
    up.inputs["To Min"].default_value = 0.0
    up.inputs["To Max"].default_value = 1.0
    nt.links.new(val, up.inputs["Value"])

    dn = nt.nodes.new("ShaderNodeMapRange")
    dn.interpolation_type = "SMOOTHERSTEP"
    dn.clamp = True
    dn.location = (loc[0], loc[1] - 160)
    dn.inputs["From Min"].default_value = vmax - feather
    dn.inputs["From Max"].default_value = vmax + feather
    dn.inputs["To Min"].default_value = 1.0
    dn.inputs["To Max"].default_value = 0.0
    nt.links.new(val, dn.inputs["Value"])

    return _math_node(nt, "MULTIPLY", up.outputs["Result"], dn.outputs["Result"], loc=(loc[0] + 180, loc[1] - 80), clamp=True)


def _mix_rgba(nt, fac, col_a, col_b, blend_type="MIX", loc=(0, 0)):
    m = nt.nodes.new("ShaderNodeMix")
    m.data_type = "RGBA"
    m.blend_type = blend_type
    m.clamp_factor = True
    m.location = loc
    if isinstance(fac, (int, float)):
        m.inputs["Factor"].default_value = fac
    else:
        nt.links.new(fac, m.inputs["Factor"])
    if isinstance(col_a, tuple):
        m.inputs["A"].default_value = col_a
    else:
        nt.links.new(col_a, m.inputs["A"])
    if isinstance(col_b, tuple):
        m.inputs["B"].default_value = col_b
    else:
        nt.links.new(col_b, m.inputs["B"])
    return m.outputs["Result"]


def _remap(nt, val, fmin, fmax, tmin, tmax, loc=(0, 0), interp="SMOOTHSTEP"):
    mr = nt.nodes.new("ShaderNodeMapRange")
    mr.clamp = True
    try:
        mr.interpolation_type = interp
    except Exception:
        pass
    mr.location = loc
    mr.inputs["From Min"].default_value = fmin
    mr.inputs["From Max"].default_value = fmax
    mr.inputs["To Min"].default_value = tmin
    mr.inputs["To Max"].default_value = tmax
    nt.links.new(val, mr.inputs["Value"])
    return mr.outputs["Result"]


def make_skin_material() -> bpy.types.Material:
    """Weathered fair-to-tan Nordic skin with SSS, pores, stubble, lips and cobalt woad."""
    mat = bpy.data.materials.new("Cassian_Skin")
    nt = ensure_node_tree(mat)
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (2200, 0)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (1850, 0)
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tc = nt.nodes.new("ShaderNodeTexCoord")
    tc.location = (-1900, 0)
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    sep.location = (-1700, 0)
    nt.links.new(tc.outputs["Object"], sep.inputs["Vector"])
    ox, oy, oz = sep.outputs["X"], sep.outputs["Y"], sep.outputs["Z"]

    def make_noise(scale, detail, rough, loc):
        n = nt.nodes.new("ShaderNodeTexNoise")
        n.location = loc
        n.inputs["Scale"].default_value = scale
        n.inputs["Detail"].default_value = detail
        n.inputs["Roughness"].default_value = rough
        nt.links.new(tc.outputs["Object"], n.inputs["Vector"])
        return n

    noise_macro = make_noise(7.0, 5.0, 0.55, (-1550, 480))
    noise_med = make_noise(36.0, 6.0, 0.62, (-1550, 220))
    noise_micro = make_noise(520.0, 8.0, 0.72, (-1550, -40))
    noise_stubble = make_noise(260.0, 7.0, 0.65, (-1550, -300))
    noise_woad = make_noise(85.0, 6.0, 0.65, (-1550, -560))

    # Base skin tones
    base_fac = _remap(nt, noise_macro.outputs["Fac"], 0.30, 0.70, 0.0, 1.0, loc=(-1250, 520))
    col = _mix_rgba(nt, base_fac, (0.272, 0.148, 0.102, 1.0), (0.376, 0.214, 0.152, 1.0), loc=(-1030, 440))
    med_fac = _math_node(nt, "MULTIPLY", noise_med.outputs["Fac"], 0.36, loc=(-1250, 260), clamp=True)
    col = _mix_rgba(nt, med_fac, col, (0.350, 0.162, 0.118, 1.0), loc=(-820, 400))

    # Cavity shading (warm russet in creases)
    ao = nt.nodes.new("ShaderNodeAmbientOcclusion")
    ao.samples = 16
    ao.inputs["Distance"].default_value = 0.055
    ao.location = (-1250, 760)
    ao_fac = _remap(nt, ao.outputs["AO"], 0.35, 0.96, 0.0, 1.0, loc=(-1030, 760))
    crevice_inv = _math_node(nt, "SUBTRACT", 1.0, ao_fac, loc=(-820, 760), clamp=True)
    col = _mix_rgba(nt, _math_node(nt, "MULTIPLY", crevice_inv, 0.45, loc=(-640, 760)), col,
                    (0.135, 0.055, 0.038, 1.0), loc=(-430, 520))

    # Subtle weathered flush on nose & cheeks
    face_front = _box_mask(nt, oy, -0.30, -0.100, 0.020, loc=(-1250, 60))
    flush_z = _smoothstep_mask(nt, oz, 1.725, 0.045, loc=(-1250, -140))
    flush_x = _smoothstep_mask(nt, ox, 0.0, 0.070, loc=(-1250, -320))
    flush = _math_node(nt, "MULTIPLY", face_front, _math_node(nt, "MULTIPLY", flush_z, flush_x))
    col = _mix_rgba(nt, _math_node(nt, "MULTIPLY", flush, 0.22, loc=(-600, 340), clamp=True), col,
                    (0.415, 0.168, 0.126, 1.0), loc=(-210, 480))

    # Fine mottling + sun freckles across nose & upper cheeks
    noise_fine = make_noise(130.0, 5.0, 0.6, (-1550, -700))
    fine_fac_skin = _math_node(nt, "MULTIPLY", noise_fine.outputs["Fac"], 0.18, loc=(-1250, -760), clamp=True)
    col = _mix_rgba(nt, fine_fac_skin, col, (0.330, 0.150, 0.108, 1.0), loc=(-600, 620))
    noise_freckle = make_noise(190.0, 2.0, 0.5, (-1550, -900))
    freckle_raw = _remap(nt, noise_freckle.outputs["Fac"], 0.60, 0.68, 0.0, 1.0, loc=(-1250, -1000))
    freckle_zone = _box_mask(nt, oz, 1.705, 1.760, 0.012, loc=(-1250, -1180))
    freckle_mask = _math_node(nt, "MULTIPLY", _math_node(nt, "MULTIPLY", freckle_raw, freckle_zone, loc=(-820, -1080)),
                              face_front, loc=(-640, -1080), clamp=True)
    col = _mix_rgba(nt, _math_node(nt, "MULTIPLY", freckle_mask, 0.22, loc=(-430, -1060), clamp=True), col,
                    (0.225, 0.095, 0.060, 1.0), loc=(-210, 700))

    # Soft eye-socket shading for natural orbital depth
    eye_mask = None
    for sx in (-1.0, 1.0):
        ex_m = _smoothstep_mask(nt, ox, sx * 0.0335, 0.027, loc=(-1020, -1100 + int((sx + 1) * 90)))
        ez_m = _smoothstep_mask(nt, oz, 1.7495, 0.021, loc=(-820, -1100 + int((sx + 1) * 90)))
        one = _math_node(nt, "MULTIPLY", ex_m, _math_node(nt, "MULTIPLY", ez_m, face_front, loc=(-420, -1100 + int((sx + 1) * 90))),
                         loc=(-240, -1100 + int((sx + 1) * 90)), clamp=True)
        eye_mask = one if eye_mask is None else _math_node(nt, "MAXIMUM", eye_mask, one, loc=(-40, -1060))
    col = _mix_rgba(nt, _math_node(nt, "MULTIPLY", eye_mask, 0.24, loc=(150, 760), clamp=True), col,
                    (0.205, 0.095, 0.070, 1.0), loc=(330, 600))

    # Lips & mouth line
    lip_x_raw = _smoothstep_mask(nt, ox, 0.0, 0.035, loc=(-1020, 180))
    lip_x = _math_node(nt, "POWER", lip_x_raw, 0.24, loc=(-820, 180), clamp=True)
    lip_z = _smoothstep_mask(nt, oz, 1.6755, 0.0138, loc=(-820, 0))
    lip_y = _box_mask(nt, oy, -0.30, -0.128, 0.010, loc=(-820, -180))
    lip_fac = _math_node(nt, "MULTIPLY", lip_x, _math_node(nt, "MULTIPLY", lip_z, lip_y, loc=(-420, 60)), loc=(-240, 160), clamp=True)
    col = _mix_rgba(nt, _math_node(nt, "MULTIPLY", lip_fac, 0.52, loc=(-40, 300), clamp=True), col,
                    (0.305, 0.115, 0.098, 1.0), loc=(150, 420))

    line_z = _smoothstep_mask(nt, oz, 1.6770, 0.0022, loc=(-820, -400))
    line_x_raw = _smoothstep_mask(nt, ox, 0.0, 0.0315, loc=(-1020, -560))
    line_x = _math_node(nt, "POWER", line_x_raw, 0.32, loc=(-820, -560), clamp=True)
    lip_line = _math_node(nt, "MULTIPLY", line_z, _math_node(nt, "MULTIPLY", line_x, lip_y, loc=(-420, -460)), loc=(-240, -440), clamp=True)
    col = _mix_rgba(nt, _math_node(nt, "MULTIPLY", lip_line, 0.78, loc=(-40, 160), clamp=True), col,
                    (0.085, 0.028, 0.026, 1.0), loc=(330, 400))

    # Light auburn-brown stubble shading
    stubble_z = _box_mask(nt, oz, 1.612, 1.692, 0.012, loc=(-820, -760))
    stubble_x = _smoothstep_mask(nt, ox, 0.0, 0.070, loc=(-820, -940))
    stubble_y = _box_mask(nt, oy, -0.30, -0.070, 0.018, loc=(-820, -1120))
    stubble_mask = _math_node(nt, "MULTIPLY", stubble_z, _math_node(nt, "MULTIPLY", stubble_x, stubble_y, loc=(-420, -940)), loc=(-240, -880), clamp=True)
    not_lip = _math_node(nt, "SUBTRACT", 1.0, lip_fac, loc=(-240, -620), clamp=True)
    stubble_mask = _math_node(nt, "MULTIPLY", stubble_mask, not_lip, loc=(-40, -820), clamp=True)
    stubble_noise_fac = _remap(nt, noise_stubble.outputs["Fac"], 0.25, 0.75, 0.0, 1.0, loc=(-1250, -760))
    stubble_amt = _math_node(nt, "MULTIPLY", stubble_mask, _math_node(nt, "MULTIPLY", stubble_noise_fac, 0.34, loc=(-40, -1000)), loc=(150, -760), clamp=True)
    col = _mix_rgba(nt, stubble_amt, col, (0.115, 0.052, 0.034, 1.0), loc=(520, 380))

    # Subtle areola / nipple tint on the chest (measured nipple landmarks)
    areola_y = _box_mask(nt, oy, -0.30, -0.120, 0.010, loc=(-820, -1240))
    areola_mask = None
    for sx in (-1.0, 1.0):
        ax_m = _smoothstep_mask(nt, ox, sx * 0.108, 0.0125, loc=(-820, -1420))
        az_m = _smoothstep_mask(nt, oz, 1.385, 0.0125, loc=(-820, -1600))
        one = _math_node(nt, "MULTIPLY", ax_m, _math_node(nt, "MULTIPLY", az_m, areola_y, loc=(-420, -1520)), loc=(-240, -1440), clamp=True)
        areola_mask = one if areola_mask is None else _math_node(nt, "MAXIMUM", areola_mask, one, loc=(-40, -1440))
    col = _mix_rgba(nt, _math_node(nt, "MULTIPLY", areola_mask, 0.60, loc=(150, -1300), clamp=True), col,
                    (0.240, 0.100, 0.080, 1.0), loc=(520, 320))

    # Cobalt-blue woad slash under his LEFT eye (+X, viewer's right)
    n_shift = _math_node(nt, "MULTIPLY", _math_node(nt, "SUBTRACT", noise_woad.outputs["Fac"], 0.5), 0.0034, loc=(-1250, -1280))
    slant_x = _math_node(nt, "ADD", 0.0362, _math_node(nt, "MULTIPLY", _math_node(nt, "SUBTRACT", 1.710, oz), 0.18, loc=(-1250, -1460)), loc=(-1050, -1360))
    x_line = _math_node(nt, "ADD", ox, n_shift, loc=(-820, -1320))
    dist_line = _math_node(nt, "ABSOLUTE", _math_node(nt, "SUBTRACT", x_line, slant_x, loc=(-640, -1360)), loc=(-460, -1360))
    w_mr = nt.nodes.new("ShaderNodeMapRange")
    w_mr.interpolation_type = "SMOOTHERSTEP"
    w_mr.clamp = True
    w_mr.location = (-260, -1360)
    w_mr.inputs["From Min"].default_value = 0.0012
    w_mr.inputs["From Max"].default_value = 0.0032
    w_mr.inputs["To Min"].default_value = 1.0
    w_mr.inputs["To Max"].default_value = 0.0
    nt.links.new(dist_line, w_mr.inputs["Value"])
    w_z = _box_mask(nt, oz, 1.694, 1.732, 0.010, loc=(-260, -1560))
    w_y = _box_mask(nt, oy, -0.30, -0.100, 0.012, loc=(-260, -1860))
    woad_mask = _math_node(nt, "MULTIPLY", w_mr.outputs["Result"], _math_node(nt, "MULTIPLY", w_z, w_y, loc=(40, -1620)), loc=(220, -1380), clamp=True)
    breakup = _remap(nt, noise_woad.outputs["Fac"], 0.18, 0.72, 0.22, 1.0, loc=(-1250, -1680))
    woad_mask = _math_node(nt, "MULTIPLY", woad_mask, breakup, loc=(420, -1360), clamp=True)
    woad_pigment = _mix_rgba(nt, noise_woad.outputs["Fac"], (0.008, 0.028, 0.180, 1.0), (0.015, 0.055, 0.300, 1.0), loc=(420, -1140))
    col = _mix_rgba(nt, _math_node(nt, "MULTIPLY", woad_mask, 0.90, loc=(680, -1060), clamp=True), col, woad_pigment, loc=(900, 320))

    nt.links.new(col, bsdf.inputs["Base Color"])

    # Roughness variation
    r_macro = _math_node(nt, "MULTIPLY", _math_node(nt, "SUBTRACT", noise_macro.outputs["Fac"], 0.5), 0.10, loc=(-1250, 2200))
    r_micro = _math_node(nt, "MULTIPLY", _math_node(nt, "SUBTRACT", noise_micro.outputs["Fac"], 0.5), 0.06, loc=(-1250, 2020))
    rough = _math_node(nt, "ADD", 0.50, _math_node(nt, "ADD", r_macro, r_micro, loc=(-1030, 2120)), loc=(-820, 2120))
    rough = _math_node(nt, "SUBTRACT", rough, _math_node(nt, "MULTIPLY", lip_fac, 0.08, loc=(-420, 2060)), loc=(-600, 2120))
    face_zone_r = _math_node(nt, "MULTIPLY", face_front, _box_mask(nt, oz, 1.655, 1.830, 0.015, loc=(-1250, 1960)),
                             loc=(-820, 2040), clamp=True)
    rough = _math_node(nt, "SUBTRACT", rough, _math_node(nt, "MULTIPLY", face_zone_r, 0.035, loc=(-420, 1920)), loc=(-240, 2040))
    rough = _math_node(nt, "ADD", rough, _math_node(nt, "MULTIPLY", woad_mask, 0.22, loc=(150, 2020)), loc=(40, 2060))
    rough = _math_node(nt, "ADD", rough, _math_node(nt, "MULTIPLY", stubble_mask, 0.05, loc=(150, 1860)), loc=(220, 2020), clamp=True)
    nt.links.new(rough, bsdf.inputs["Roughness"])

    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.42
    if "IOR" in bsdf.inputs:
        bsdf.inputs["IOR"].default_value = 1.40
    if "Subsurface Weight" in bsdf.inputs:
        sss_w = _math_node(nt, "MULTIPLY", _math_node(nt, "SUBTRACT", 1.0, woad_mask, loc=(680, 1820), clamp=True), 0.18, loc=(900, 1820))
        nt.links.new(sss_w, bsdf.inputs["Subsurface Weight"])
    if "Subsurface Scale" in bsdf.inputs:
        bsdf.inputs["Subsurface Scale"].default_value = 0.009
    if "Subsurface Radius" in bsdf.inputs:
        bsdf.inputs["Subsurface Radius"].default_value = (1.0, 0.34, 0.18)
    try:
        bsdf.subsurface_method = "RANDOM_WALK"
    except Exception:
        pass

    pore_height = _math_node(nt, "ADD", noise_micro.outputs["Fac"], _math_node(nt, "MULTIPLY", noise_med.outputs["Fac"], 0.35, loc=(-1250, 1700)), loc=(-1030, 1680))
    bump = nt.nodes.new("ShaderNodeBump")
    bump.location = (1550, -220)
    bump.inputs["Strength"].default_value = 0.34
    bump.inputs["Distance"].default_value = 0.0010
    nt.links.new(pore_height, bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def make_nail_material() -> bpy.types.Material:
    mat = bpy.data.materials.new("Cassian_Nail")
    nt = ensure_node_tree(mat)
    bsdf = nt.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (0.54, 0.355, 0.295, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.26
        if "Coat Weight" in bsdf.inputs:
            bsdf.inputs["Coat Weight"].default_value = 0.45
        if "Coat Roughness" in bsdf.inputs:
            bsdf.inputs["Coat Roughness"].default_value = 0.12
        if "Subsurface Weight" in bsdf.inputs:
            bsdf.inputs["Subsurface Weight"].default_value = 0.15
        if "Subsurface Scale" in bsdf.inputs:
            bsdf.inputs["Subsurface Scale"].default_value = 0.004
    return mat


def make_lash_material() -> bpy.types.Material:
    mat = bpy.data.materials.new("Cassian_Lash_DarkAuburn")
    nt = ensure_node_tree(mat)
    bsdf = nt.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (0.045, 0.020, 0.012, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.55
    return mat


def make_hair_material(name: str, color: tuple[float, float, float], roughness: float = 0.32) -> bpy.types.Material:
    """Principled Hair BSDF (Chiang) with direct copper/auburn coloring."""
    mat = bpy.data.materials.new(name)
    nt = ensure_node_tree(mat)
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (520, 0)
    hair = nt.nodes.new("ShaderNodeBsdfHairPrincipled")
    hair.location = (180, 0)
    nt.links.new(hair.outputs["BSDF"], out.inputs["Surface"])
    try:
        hair.model = "CHIANG"
        hair.parametrization = "COLOR"
    except Exception:
        pass
    if "Color" in hair.inputs:
        hair.inputs["Color"].default_value = (color[0], color[1], color[2], 1.0)
    if "Roughness" in hair.inputs:
        hair.inputs["Roughness"].default_value = roughness
    if "Radial Roughness" in hair.inputs:
        hair.inputs["Radial Roughness"].default_value = 0.55
    if "Coat" in hair.inputs:
        hair.inputs["Coat"].default_value = 0.06
    if "IOR" in hair.inputs:
        hair.inputs["IOR"].default_value = 1.55
    if "Random Roughness" in hair.inputs:
        try:
            hair.inputs["Random Roughness"].default_value = 0.15
        except Exception:
            pass
    return mat


def make_scalp_material() -> bpy.types.Material:
    mat = bpy.data.materials.new("Cassian_Scalp_DarkAuburn")
    nt = ensure_node_tree(mat)
    bsdf = nt.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (0.070, 0.024, 0.012, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.78
    return mat


def make_eye_material() -> bpy.types.Material:
    """Pale blue-grey Nordic eye with radial iris fibers, limbal ring, pupil & glossy cornea."""
    mat = bpy.data.materials.new("Cassian_Eyes_BlueGrey")
    nt = ensure_node_tree(mat)
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (1500, 0)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (1150, 0)
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tc = nt.nodes.new("ShaderNodeTexCoord")
    tc.location = (-1500, 0)
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    sep.location = (-1300, 0)
    nt.links.new(tc.outputs["Object"], sep.inputs["Vector"])
    ox, oy, oz = sep.outputs["X"], sep.outputs["Y"], sep.outputs["Z"]

    r2 = _math_node(nt, "ADD",
                    _math_node(nt, "MULTIPLY", ox, ox, loc=(-1100, 120)),
                    _math_node(nt, "MULTIPLY", oz, oz, loc=(-1100, -60)), loc=(-920, 40))
    r = _math_node(nt, "SQRT", r2, loc=(-760, 40))
    r_safe = _math_node(nt, "MAXIMUM", r, 0.00005, loc=(-600, 40))
    nx = _math_node(nt, "DIVIDE", ox, r_safe, loc=(-440, 140))
    nz = _math_node(nt, "DIVIDE", oz, r_safe, loc=(-440, -40))

    comb = nt.nodes.new("ShaderNodeCombineXYZ")
    comb.location = (-240, 120)
    nt.links.new(_math_node(nt, "MULTIPLY", nx, 3.2, loc=(-360, 220)), comb.inputs["X"])
    nt.links.new(_math_node(nt, "MULTIPLY", nz, 3.2, loc=(-360, 40)), comb.inputs["Y"])
    nt.links.new(_math_node(nt, "MULTIPLY", r, 40.0, loc=(-360, -120)), comb.inputs["Z"])
    fiber_noise = nt.nodes.new("ShaderNodeTexNoise")
    fiber_noise.location = (-40, 200)
    fiber_noise.inputs["Scale"].default_value = 5.5
    fiber_noise.inputs["Detail"].default_value = 8.0
    fiber_noise.inputs["Roughness"].default_value = 0.68
    nt.links.new(comb.outputs["Vector"], fiber_noise.inputs["Vector"])

    fine_noise = nt.nodes.new("ShaderNodeTexNoise")
    fine_noise.location = (-40, -120)
    fine_noise.inputs["Scale"].default_value = 22.0
    fine_noise.inputs["Detail"].default_value = 6.0
    fine_noise.inputs["Roughness"].default_value = 0.6
    nt.links.new(comb.outputs["Vector"], fine_noise.inputs["Vector"])

    front = _math_node(nt, "LESS_THAN", oy, 0.0, loc=(-920, 420))

    # Iris radius ~5.6 mm on an 11.8 mm eyeball
    iris_mr = nt.nodes.new("ShaderNodeMapRange")
    iris_mr.interpolation_type = "SMOOTHERSTEP"
    iris_mr.clamp = True
    iris_mr.location = (-400, 480)
    iris_mr.inputs["From Min"].default_value = 0.0052
    iris_mr.inputs["From Max"].default_value = 0.0061
    iris_mr.inputs["To Min"].default_value = 1.0
    iris_mr.inputs["To Max"].default_value = 0.0
    nt.links.new(r, iris_mr.inputs["Value"])

    pupil_mr = nt.nodes.new("ShaderNodeMapRange")
    pupil_mr.interpolation_type = "SMOOTHERSTEP"
    pupil_mr.clamp = True
    pupil_mr.location = (-400, 280)
    pupil_mr.inputs["From Min"].default_value = 0.0017
    pupil_mr.inputs["From Max"].default_value = 0.0023
    pupil_mr.inputs["To Min"].default_value = 1.0
    pupil_mr.inputs["To Max"].default_value = 0.0
    nt.links.new(r, pupil_mr.inputs["Value"])

    limbal_mr = nt.nodes.new("ShaderNodeMapRange")
    limbal_mr.interpolation_type = "SMOOTHSTEP"
    limbal_mr.clamp = True
    limbal_mr.location = (-400, 80)
    limbal_mr.inputs["From Min"].default_value = 0.0041
    limbal_mr.inputs["From Max"].default_value = 0.0058
    limbal_mr.inputs["To Min"].default_value = 0.0
    limbal_mr.inputs["To Max"].default_value = 1.0
    nt.links.new(r, limbal_mr.inputs["Value"])

    fiber_fac = _remap(nt, fiber_noise.outputs["Fac"], 0.25, 0.75, 0.0, 1.0, loc=(-240, -300))
    iris_base = _mix_rgba(nt, fiber_fac, (0.085, 0.155, 0.215, 1.0), (0.240, 0.350, 0.420, 1.0), loc=(20, 240))
    fine_fac = _math_node(nt, "MULTIPLY", fine_noise.outputs["Fac"], 0.25, loc=(-240, -480), clamp=True)
    iris_col = _mix_rgba(nt, fine_fac, iris_base, (0.38, 0.46, 0.52, 1.0), loc=(220, 220))
    collarette = _smoothstep_mask(nt, r, 0.0029, 0.0012, loc=(-400, -140))
    iris_col = _mix_rgba(nt, _math_node(nt, "MULTIPLY", collarette, 0.25, loc=(20, -100), clamp=True),
                         iris_col, (0.32, 0.29, 0.21, 1.0), loc=(420, 220))
    iris_col = _mix_rgba(nt, _math_node(nt, "MULTIPLY", limbal_mr.outputs["Result"], 0.88, loc=(20, -260), clamp=True),
                         iris_col, (0.015, 0.030, 0.055, 1.0), loc=(620, 220))

    vein_noise = nt.nodes.new("ShaderNodeTexNoise")
    vein_noise.location = (-240, -720)
    vein_noise.inputs["Scale"].default_value = 55.0
    vein_noise.inputs["Detail"].default_value = 8.0
    vein_noise.inputs["Roughness"].default_value = 0.7
    nt.links.new(tc.outputs["Object"], vein_noise.inputs["Vector"])
    vein_thresh = _remap(nt, vein_noise.outputs["Fac"], 0.52, 0.74, 0.0, 1.0, loc=(20, -720))
    periph = _remap(nt, r, 0.0058, 0.0100, 0.0, 1.0, loc=(-400, -560))
    vein_fac = _math_node(nt, "MULTIPLY", vein_thresh, _math_node(nt, "MULTIPLY", periph, 0.25, loc=(220, -560)), loc=(420, -720), clamp=True)
    sclera = _mix_rgba(nt, vein_fac, (0.52, 0.485, 0.455, 1.0), (0.42, 0.18, 0.15, 1.0), loc=(620, -120))

    iris_mask = _math_node(nt, "MULTIPLY", iris_mr.outputs["Result"], front, loc=(620, 480))
    eye_col = _mix_rgba(nt, iris_mask, sclera, iris_col, loc=(860, 160))
    pupil_mask = _math_node(nt, "MULTIPLY", pupil_mr.outputs["Result"], front, loc=(860, 420))
    eye_col = _mix_rgba(nt, pupil_mask, eye_col, (0.004, 0.004, 0.006, 1.0), loc=(1040, 160))

    nt.links.new(eye_col, bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.06
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.55
    if "IOR" in bsdf.inputs:
        bsdf.inputs["IOR"].default_value = 1.38
    if "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = 1.0
    if "Coat Roughness" in bsdf.inputs:
        bsdf.inputs["Coat Roughness"].default_value = 0.02
    return mat


# ---------------------------------------------------------------------------
# 9. NEUTRAL STUDIO LIGHTING & ORTHOGRAPHIC TURNAROUND CAMERAS
# ---------------------------------------------------------------------------

def add_area_light(
    col: bpy.types.Collection,
    name: str,
    loc: Sequence[float],
    target: Sequence[float],
    energy: float,
    size: float = 2.8,
    color: Sequence[float] = (1.0, 1.0, 1.0),
) -> bpy.types.Object:
    bpy.ops.object.light_add(type="AREA", location=loc)
    obj = bpy.context.active_object
    obj.name = name
    obj.data.energy = energy
    obj.data.size = size
    obj.data.color = color
    direction = Vector(target) - Vector(loc)
    obj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    link_only(obj, col)
    return obj


def add_camera(
    col: bpy.types.Collection,
    name: str,
    loc: Sequence[float],
    target: Sequence[float],
    ortho_scale: float | None = 2.08,
    lens: float = 70.0,
) -> bpy.types.Object:
    bpy.ops.object.camera_add(location=loc)
    cam = bpy.context.active_object
    cam.name = name
    if ortho_scale is not None:
        cam.data.type = "ORTHO"
        cam.data.ortho_scale = ortho_scale
    else:
        cam.data.type = "PERSP"
        cam.data.lens = lens
    direction = Vector(target) - Vector(loc)
    cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    link_only(cam, col)
    return cam


def build_studio(scene: bpy.types.Scene, col: bpy.types.Collection) -> dict[str, bpy.types.Object]:
    tgt = (0.0, -0.06, TARGET_CENTER_Z)
    add_area_light(col, "Key_FrontTopLeft", (2.1, -2.9, 2.40), tgt, energy=275.0, size=1.9, color=(1.0, 0.985, 0.965))
    add_area_light(col, "Fill_FrontRight", (-2.5, -2.4, 1.30), tgt, energy=55.0, size=3.4, color=(0.93, 0.96, 1.0))
    add_area_light(col, "Side_LeftFill", (3.8, 0.4, 1.55), tgt, energy=82.0, size=3.0, color=(0.98, 0.99, 1.0))
    add_area_light(col, "Back_Key", (-1.2, 3.4, 2.20), tgt, energy=215.0, size=2.6, color=(0.98, 0.99, 1.0))
    add_area_light(col, "Back_Fill", (2.0, 3.2, 1.35), tgt, energy=70.0, size=3.2, color=(0.97, 0.98, 1.0))

    cams = {
        "front": add_camera(col, "Cam_Front", (0.0, -4.0, TARGET_CENTER_Z), tgt, ortho_scale=2.08),
        "side_left": add_camera(col, "Cam_Side_Left", (4.0, -0.06, TARGET_CENTER_Z), tgt, ortho_scale=2.08),
        "side_right": add_camera(col, "Cam_Side_Right", (-4.0, -0.06, TARGET_CENTER_Z), tgt, ortho_scale=2.08),
        "back": add_camera(col, "Cam_Back", (0.0, 4.0, TARGET_CENTER_Z), tgt, ortho_scale=2.08),
        "head_closeup": add_camera(col, "Cam_Head_CloseUp", (0.0, -2.0, 1.745), (0.0, -0.06, 1.745), ortho_scale=0.40),
        "head_three_quarter": add_camera(col, "Cam_Head_ThreeQuarter", (1.25, -1.75, 1.80), (0.0, -0.05, 1.72), ortho_scale=0.42),
        "three_quarter": add_camera(col, "Cam_ThreeQuarter", (2.20, -4.60, 1.25), (0.0, -0.05, 0.95), ortho_scale=None, lens=72.0),
    }
    scene.camera = cams["front"]
    return cams


# ---------------------------------------------------------------------------
# 10. RENDER & TURNAROUND COMPOSITE
# ---------------------------------------------------------------------------

def composite_turnaround(front_path: str, side_path: str, back_path: str, out_path: str) -> None:
    try:
        from PIL import Image
    except ImportError:
        imgs = [bpy.data.images.load(p, check_existing=False) for p in (front_path, side_path, back_path)]
        w, h = imgs[0].size
        arrs = []
        for im in imgs:
            px = np.array(im.pixels[:], dtype=np.float32).reshape((h, w, 4))
            bg = np.array([0.46, 0.47, 0.49], dtype=np.float32)
            a = px[:, :, 3:4]
            comp = px[:, :, :3] * a + bg * (1.0 - a)
            rgba = np.concatenate([comp, np.ones((h, w, 1), dtype=np.float32)], axis=2)
            arrs.append(rgba)
            bpy.data.images.remove(im)
        sheet_arr = np.concatenate(arrs, axis=1)
        out_img = bpy.data.images.new("TurnaroundSheetTmp", width=w * 3, height=h, alpha=True)
        out_img.pixels.foreach_set(sheet_arr.ravel())
        out_img.filepath_raw = out_path
        out_img.file_format = "PNG"
        out_img.save()
        bpy.data.images.remove(out_img)
        return

    panels = [Image.open(p).convert("RGBA") for p in (front_path, side_path, back_path)]
    w, h = panels[0].size
    sheet = Image.new("RGBA", (w * 3, h), (154, 158, 164, 255))
    for i, p in enumerate(panels):
        sheet.alpha_composite(p, dest=(i * w, 0))
    sheet.save(out_path)


def render_views(
    scene: bpy.types.Scene,
    cams: dict[str, bpy.types.Object],
    render_dir: str,
    height: int,
) -> None:
    os.makedirs(render_dir, exist_ok=True)
    body_w = int(round(height * 0.68))
    paths = {}

    jobs = [
        ("front", body_w, height),
        ("side_left", body_w, height),
        ("back", body_w, height),
        ("head_closeup", int(round(height * 0.72)), int(round(height * 0.72))),
        ("head_three_quarter", int(round(height * 0.72)), int(round(height * 0.72))),
        ("three_quarter", body_w, height),
    ]
    for key, w, h in jobs:
        scene.camera = cams[key]
        scene.render.resolution_x = w
        scene.render.resolution_y = h
        scene.render.resolution_percentage = 100
        out_file = os.path.abspath(os.path.join(render_dir, f"{key}.png"))
        scene.render.filepath = out_file
        bpy.ops.render.render(write_still=True)
        paths[key] = out_file
        print(f"[Cassian] Rendered {out_file} ({w}x{h})")

    scene.camera = cams["front"]
    sheet_path = os.path.abspath(os.path.join(render_dir, "turnaround_sheet.png"))
    composite_turnaround(paths["front"], paths["side_left"], paths["back"], sheet_path)
    print(f"[Cassian] Composited {sheet_path}")


# ---------------------------------------------------------------------------
# 11. MAIN
# ---------------------------------------------------------------------------

def main() -> None:
    args = parse_args()
    scene = configure_scene(samples=args.samples, use_gpu=args.gpu)

    col_body = make_collection(scene, "Cassian_Body")
    col_feat = make_collection(scene, "Cassian_Head_Features")
    col_hair = make_collection(scene, "Cassian_Hair")
    col_studio = make_collection(scene, "Turnaround_Studio")

    mat_skin = make_skin_material()
    mat_nail = make_nail_material()
    mat_eye = make_eye_material()
    mat_lash = make_lash_material()
    mat_brow = make_hair_material("Cassian_Brow_Hair", (0.082, 0.028, 0.011), roughness=0.40)
    mat_stubble = make_hair_material("Cassian_Stubble", (0.115, 0.052, 0.032), roughness=0.45)
    mat_hair_main = make_hair_material("Cassian_Hair_Copper", (0.065, 0.014, 0.0050), roughness=0.32)
    mat_hair_dark = make_hair_material("Cassian_Hair_AuburnDark", (0.022, 0.0050, 0.0020), roughness=0.36)
    mat_hair_hi = make_hair_material("Cassian_Hair_CopperHighlight", (0.110, 0.025, 0.007), roughness=0.30)
    mat_scalp = make_scalp_material()

    body, body_data = build_base_body(col_body, mat_skin, mat_nail, os.path.abspath(args.body_asset))
    build_eyes_and_lashes(col_feat, mat_eye, mat_lash)
    build_eyebrows(col_feat, body, mat_brow)
    build_stubble(col_feat, body, mat_stubble)
    build_hair(col_hair, body, body_data, mat_hair_main, mat_hair_dark, mat_hair_hi, mat_scalp)
    cams = build_studio(scene, col_studio)

    bbox = [body.matrix_world @ Vector(c) for c in body.bound_box]
    bbox_z = [v.z for v in bbox]
    bbox_x = [v.x for v in bbox]
    print(
        f"[Cassian] Loaded base body: {len(body.data.vertices)} verts, "
        f"{len(body.data.polygons)} polys | "
        f"height={max(bbox_z) - min(bbox_z):.3f}m (min_z={min(bbox_z):.4f}, max_z={max(bbox_z):.3f}) | "
        f"span_x={max(bbox_x) - min(bbox_x):.3f}m"
    )

    if args.save:
        save_path = os.path.abspath(args.save)
        os.makedirs(os.path.dirname(save_path), exist_ok=True)
        bpy.ops.wm.save_as_mainfile(filepath=save_path)
        print(f"[Cassian] Saved {save_path}")

    if args.render_dir:
        render_views(scene, cams, args.render_dir, height=args.height)


if __name__ == "__main__":
    main()
