#!/usr/bin/env python3
"""Regenerate tools/blender/assets/cassian_body.npz using the MPFB (MakeHuman) extension.

One-time authoring tool (NOT required at runtime by cassian_base_mesh.py).
Requires the MPFB extension (https://extensions.blender.org/add-ons/mpfb/, MakeHuman CC0 assets):

    # install MPFB into a temporary or normal Blender config, then:
    blender --background --python tools/blender/generate_base_body_mpfb.py -- \\
        --out tools/blender/assets/cassian_body.npz

Builds an athletic heroic Nordic male base body (1.86 m, feet on Z=0, facing -Y) with
MakeHuman macro + detail targets, bakes shape keys, drops helper geometry, and writes
vertices, quad faces, and vertex-group masks (scalp, lips, fingernails, toenails, nipple, ears).
"""

from __future__ import annotations

import argparse
import os
import sys

import bpy
import numpy as np


TARGETS = [
    ("torso/torso-muscle-pectoral-incr", 0.85),
    ("torso/torso-muscle-dorsi-incr", 0.85),
    ("torso/torso-vshape-incr", 0.75),
    ("torso/measure-shoulder-dist-incr", 0.55),
    ("stomach/stomach-tone-incr", 0.45),
    ("arms/l-upperarm-muscle-incr", 0.85),
    ("arms/r-upperarm-muscle-incr", 0.85),
    ("arms/l-upperarm-shoulder-muscle-incr", 0.85),
    ("arms/r-upperarm-shoulder-muscle-incr", 0.85),
    ("arms/l-lowerarm-muscle-incr", 0.70),
    ("arms/r-lowerarm-muscle-incr", 0.70),
    ("legs/l-upperleg-muscle-incr", 0.70),
    ("legs/r-upperleg-muscle-incr", 0.70),
    ("legs/l-lowerleg-muscle-incr", 0.70),
    ("legs/r-lowerleg-muscle-incr", 0.70),
    ("hip/hip-scale-horiz-decr", 0.35),
    ("neck/neck-scale-horiz-incr", 0.20),
    ("head/head-square", 0.50),
    ("chin/chin-prominent-incr", 0.45),
    ("chin/chin-width-incr", 0.50),
    ("cheek/l-cheek-bones-incr", 0.50),
    ("cheek/r-cheek-bones-incr", 0.50),
    ("nose/nose-greek-incr", 0.35),
    ("mouth/mouth-scale-horiz-incr", 0.38),
    ("mouth/mouth-cupidsbow-incr", 0.20),
    ("mouth/mouth-upperlip-width-incr", 0.15),
    ("mouth/mouth-lowerlip-width-incr", 0.15),
    ("eyes/l-eye-scale-incr", 0.55),
    ("eyes/r-eye-scale-incr", 0.55),
    ("eyes/l-eye-height1-incr", 0.45),
    ("eyes/r-eye-height1-incr", 0.45),
    ("eyes/l-eye-height2-incr", 0.60),
    ("eyes/r-eye-height2-incr", 0.60),
    ("eyes/l-eye-height3-incr", 0.40),
    ("eyes/r-eye-height3-incr", 0.40),
    ("eyes/l-eye-corner1-up", 0.15),
    ("eyes/r-eye-corner1-up", 0.15),
    ("eyes/l-eye-corner2-up", 0.35),
    ("eyes/r-eye-corner2-up", 0.35),
    ("nose/nose-scale-horiz-incr", 0.12),
    ("nose/nose-width2-incr", 0.15),
]


def parse_args():
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []
    p = argparse.ArgumentParser()
    p.add_argument("--out", type=str, default="tools/blender/assets/cassian_body.npz")
    p.add_argument("--target-root", type=str, default="", help="Optional MPFB data/targets override.")
    return p.parse_args(argv)


def main():
    args = parse_args()
    from bl_ext.user_default.mpfb.services.targetservice import TargetService
    from bl_ext.user_default.mpfb.services.humanservice import HumanService

    bpy.ops.wm.read_factory_settings(use_empty=True)
    # Locate the MPFB extension data directory from the imported module file.
    import importlib

    svc_mod = importlib.import_module("bl_ext.user_default.mpfb.services.targetservice")
    pkg_dir = os.path.dirname(os.path.dirname(os.path.abspath(svc_mod.__file__)))  # .../mpfb
    troot = args.target_root or os.path.join(pkg_dir, "data", "targets")

    macro = TargetService.get_default_macro_info_dict()
    macro.update({
        "gender": 1.0,
        "age": 0.43,
        "muscle": 0.95,
        "weight": 0.28,
        "proportions": 0.90,
        "height": 0.75,
    })
    macro["race"] = {"asian": 0.0, "caucasian": 1.0, "african": 0.0}
    bm = HumanService.create_human(
        mask_helpers=True, detailed_helpers=False, extra_vertex_groups=True,
        feet_on_ground=True, scale=0.1, macro_detail_dict=macro,
    )
    for rel, w in TARGETS:
        path = os.path.join(troot, rel + ".target.gz")
        if not os.path.exists(path):
            print("[MPFB] missing target:", path)
            continue
        TargetService.load_target(bm, path, weight=w)

    bpy.context.view_layer.objects.active = bm
    bm.select_set(True)
    bpy.ops.object.shape_key_remove(all=True, apply_mix=True)
    for m in list(bm.modifiers):
        bm.modifiers.remove(m)

    gidx = {g.name: g.index for g in bm.vertex_groups}
    n = len(bm.data.vertices)
    masks = {k: np.zeros(n, dtype=bool) for k in ("body", "scalp", "lips", "fingernails", "toenails", "nipple", "nippleTip", "ears")}
    name_by_idx = {v: k for k, v in gidx.items() if k in masks}
    for v in bm.data.vertices:
        for gr in v.groups:
            if gr.group in name_by_idx and gr.weight > 0.5:
                masks[name_by_idx[gr.group]][v.index] = True

    co = np.empty(n * 3, dtype=np.float32)
    bm.data.vertices.foreach_get("co", co)
    co = co.reshape(n, 3)
    body_mask = masks["body"]
    idxmap = -np.ones(n, dtype=np.int32)
    idxmap[body_mask] = np.arange(int(body_mask.sum()), dtype=np.int32)
    verts = co[body_mask].copy()
    faces = []
    for p in bm.data.polygons:
        vs = list(p.vertices)
        if all(body_mask[i] for i in vs):
            faces.append([int(idxmap[i]) for i in vs])
    faces = np.array(faces, dtype=np.int32)

    # Normalize to 1.86 m, feet at Z=0, centered on X=0.
    zmin, zmax = float(verts[:, 2].min()), float(verts[:, 2].max())
    verts *= 1.86 / (zmax - zmin)
    verts[:, 2] -= verts[:, 2].min()
    verts[:, 0] -= 0.5 * (verts[:, 0].min() + verts[:, 0].max())

    out = {
        "verts": verts.astype(np.float32),
        "faces": faces.astype(np.int32),
    }
    for k in ("scalp", "lips", "fingernails", "toenails", "nipple", "nippleTip", "ears"):
        out[k] = masks[k][body_mask].astype(bool)

    out_path = os.path.abspath(args.out)
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    np.savez_compressed(out_path, **out)
    print(f"[MPFB] Wrote {out_path}: {verts.shape[0]} verts, {faces.shape[0]} faces, height={verts[:,2].max():.3f}m")


if __name__ == "__main__":
    main()
