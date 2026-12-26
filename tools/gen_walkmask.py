#!/usr/bin/env python3
"""Generates assets/levels/hearthstead_crossing_walkmask.png from the painted
background art (assets/levels/hearthstead_crossing_bg.png).

Coordinate spaces
-----------------
gen   : 2000x896 authoring space (1 unit ~ 2.56 world px). All shapes below
        are measured against the art with gridded crops.
def   : intro.ron space. def = (gen_x * 2.56, gen_y * 2.5714); the game maps
        def -> world via (x - 2560, 1152 - y) for the 5120x2304 world.
mask  : 683x307 PNG, RGB, white = walkable. Authored at 4x supersampling and
        downscaled with a >=100 threshold to avoid 1-px rounding artifacts.

The game y-flips mask rows (PNG pixel (tx, H-1-ty)); the verifier below
mirrors src/world/mod.rs footprint sampling (9 pts, radius 14).

Usage: python3 tools/gen_walkmask.py [--mask-only]
"""
from __future__ import annotations

import math
import sys
from collections import deque

from PIL import Image, ImageDraw

GEN_W, GEN_H = 2000, 896
MASK_W, MASK_H = 683, 307
SS = 4
WORLD_W, WORLD_H = 5120.0, 2304.0
DEF_CX, DEF_CY = WORLD_W / 2.0, WORLD_H / 2.0          # (2560, 1152)
GEN_SX, GEN_SY = WORLD_W / GEN_W, WORLD_H / GEN_H      # 2.56, 2.5714
FOOTPRINT_R = 14.0

HW, HH = MASK_W * SS, MASK_H * SS
SX, SY = HW / GEN_W, HH / GEN_H

# ---------------------------------------------------------------- geometry --
WHITE_POLYS = [
    # SW trailhead clearing (signpost / cairn / sled area)
    [(80, 555), (210, 540), (360, 560), (520, 600), (560, 680), (540, 760),
     (460, 820), (340, 850), (180, 850), (80, 815)],
    # open snowfield (main)
    [(110, 560), (120, 470), (180, 440), (300, 430), (420, 440), (520, 450),
     (600, 470), (640, 520), (620, 570), (540, 590), (420, 600), (300, 600),
     (180, 590)],
    # open snowfield (north shelf, up to the slope)
    [(110, 440), (120, 330), (150, 270), (260, 250), (400, 250), (520, 260),
     (600, 280), (640, 330), (640, 430), (520, 450), (300, 440), (160, 450)],
    # north slope between the field and the frozen pond
    [(420, 165), (1000, 158), (1000, 245), (640, 250), (420, 240)],
    # courtyard paving in front of the longhouse door
    [(1235, 470), (1330, 450), (1440, 432), (1488, 468), (1462, 540),
     (1478, 595), (1430, 625), (1395, 640), (1330, 610), (1265, 600),
     (1240, 540)],
]

WHITE_ELLIPSES = [
    # frozen pond ice (walkable, mirrors the shrine lake)
    (945, 233, 112, 85),
    # shrine lake ice (reaches the den shelf)
    (1835, 240, 132, 100),
]

# Generous white fills; the blocker pass below carves the art props out.
WHITE_RECTS = [
    (830, 150, 1070, 465),      # pond surroundings + corridor to the ring
    (800, 450, 1010, 615),      # waystone ring cobbles
    (920, 455, 1075, 590),      # pocket between ring and courtyard
    (1245, 560, 1460, 896),     # camp + bridge approach
    (1430, 555, 1600, 700),     # west bank below the camp
    (1440, 690, 1620, 896),     # west bank at the bridge head
    (1665, 335, 1952, 625),     # east bank (shrine ring + bridge landing)
    (78, 780, 470, 896),        # trailhead bottom snow
    (775, 700, 1250, 896),      # village-south snow (ring -> camp corridor)
]

ROAD_CIRCLES = [
    (300, 850, 55), (340, 785, 58), (395, 715, 60), (450, 645, 60),
    (505, 575, 58), (560, 510, 58), (620, 480, 58), (685, 465, 58),
    (750, 485, 60), (800, 560, 50),
]
RING_CIRCLE = (890, 530, 85, 72)          # cobble ring around the waystone
EAST_ROAD_CIRCLE = (950, 605, 42)
SOUTH_CONNECTOR = (955, 670, 40)   # road end -> village-south snow         # road end east of the waystone
STEPS_RECT = (1415, 375, 1495, 470)       # longhouse door steps
SEAM_BRIDGE = (420, 230, 700, 270)        # field <-> north slope seam
BRIDGE_DECK = [                            # timber bridge deck (SW -> NE)
    (1500, 835, 50), (1550, 780, 50), (1600, 720, 50), (1650, 660, 50),
    (1680, 615, 50),
]

BLOCK_RECTS = [
    (0, 0, 1000, 150),          # top cliff band
    (0, 0, 108, 460),           # left pine wall
    (108, 148, 420, 262),       # pines between left wall and the slope
    (1000, 0, 1120, 155),       # pines above the pond
    (1290, 40, 1500, 400),      # longhouse main body
    (1150, 40, 1335, 510),      # longhouse west wing
    (1000, 335, 1095, 405),     # barrels north of the mound
    (806, 415, 902, 560),       # waystone stone + base slab
    (90, 650, 175, 892),        # trailhead signpost
    (205, 698, 285, 845),       # trailhead cairn
    (495, 528, 660, 620),       # drag sled
    (995, 580, 1165, 710),      # long log west of the cliff
    (1080, 545, 1240, 745),     # cliff outcrop + fence + crates
    (1200, 770, 1310, 860),     # log south-east of the boulder
    (545, 670, 695, 790),       # south-west log 1
    (580, 740, 780, 890),       # south-west log 2 (+ boulder)
    (0, 470, 78, 896),          # bottom-left pines
    (1525, 190, 1565, 350),     # banner pole
    (1245, 418, 1308, 502),     # crates by the door
    (1308, 436, 1356, 510),     # chest under the eave
    (1282, 620, 1352, 702),     # archery target
    (1930, 600, 2000, 748),     # right-bank cliff shelf
    (1945, 55, 2000, 500),      # right-edge pine band
    (1845, 0, 2000, 140),       # den mouth
]

BLOCK_ELLIPSES = [
    (822, 210, 45, 80),         # pines north-west of the pond
    (978, 432, 38, 33),         # snow-mound rock by the ring
    (1128, 450, 52, 115),       # tall pine between ring and courtyard
    (330, 515, 35, 30),         # boulder on the trailhead approach
    (1155, 745, 45, 48),        # boulder at the cliff base (SE village)
    (1375, 715, 32, 28),        # camp firepit
    (1460, 760, 18, 26),        # camp barrel
    (1872, 612, 40, 65),        # pine on the east bank
    (1780, 320, 22, 22),        # shrine standing stone
    (1885, 338, 22, 22),        # shrine standing stone
    (1855, 435, 22, 22),        # shrine standing stone
    (1925, 420, 22, 22),        # shrine standing stone
    (1902, 285, 50, 48),        # crystal pedestal
    (1650, 130, 55, 75),        # rocks west of the den
    (592, 868, 18, 28),         # pine tip on the south snow
]

BLOCK_POLYS = [
    [(1745, 760), (1850, 730), (2000, 745), (2000, 896), (1745, 896)],  # SE cliffs
]

RIVER_CENTER = [          # S-curve from the top edge to the SE corner
    (1700, -10), (1665, 60), (1620, 140), (1600, 220), (1615, 290),
    (1640, 350), (1600, 420), (1555, 480), (1531, 530), (1570, 590),
    (1630, 650), (1690, 710), (1730, 770), (1770, 820), (1840, 855),
    (1930, 885),
]
RIVER_RX, RIVER_RY = 54, 48

# Blockers re-punched after the crossing repaints so roads/bridges cannot
# whitewash them (order matters: this runs last).
REBLOCK_RECTS = [
    (806, 415, 902, 560),       # waystone (ring cobble circle overlaps it)
    (205, 698, 285, 845),       # cairn (trailhead road circle overlaps it)
    (495, 528, 660, 620),       # sled ((505,575) road circle clips it)
]
REBLOCK_ELLIPSES = [
    (978, 432, 38, 33),         # mound rock (ring circle clips it)
]

# --------------------------------------------------------------- entities --
# gen coords; verified walkable + flood-reachable before writing intro.ron.
ENTITIES = {
    "PlayerSpawn":    (250, 650),
    "WaystoneCache":  (960, 540),
    "Wolf_swroad":    (420, 655),
    "Wolf_field":     (460, 520),
    "Wolf_pond":      (990, 300),
    "Wolf_meadow":    (300, 560),
    "Wolf_bridge":    (1660, 640),
    "Wolf_shrineA":   (1820, 300),
    "Wolf_shrineB":   (1885, 395),
    "Wolf_lake":      (1795, 175),
    "Wolf_den":       (1900, 165),
    "Wolf_eastbank":  (1935, 545),
    "CampsiteChest":  (1330, 755),
    "WeaponRack":     (1265, 630),
    "TrainingDummy":  (1370, 655),
    "Brazier1":       (1300, 560),
    "Brazier2":       (1450, 505),
    "Crate_trail":    (120, 600),
    "Crate_village":  (1330, 530),
    "Barrel_trail":   (420, 820),
    "Barrel_village": (1040, 430),
    "IceCrystal":     (1915, 355),
    "IceCrystalAlt":  (1915, 195),
    "npc_astrid":     (1270, 530),
    "npc_freya":      (1450, 570),
    "portal_door":    (1430, 430),
    "exit_spawn":     (1440, 470),
}

# Points that must stay BLOCKED (art props the player must not walk through).
BLOCK_CHECKS = {
    "cliffs_top":     (700, 80),
    "den_mouth":      (1920, 60),
    "river_mid":      (1600, 420),
    "river_lower":    (1740, 780),
    "house_body":     (1350, 200),
    "house_wing":     (1200, 300),
    "waystone_stone": (860, 480),
    "signpost":       (130, 760),
    "cairn":          (250, 780),
    "sled":           (570, 570),
    "cliff_cluster":  (1150, 620),
    "tall_pine":      (1128, 450),
    "pond_pine":      (830, 210),
    "mound_rock":     (978, 432),
    "barrels_village":(1048, 370),
    "village_log":    (1080, 645),
    "boulder_se":     (1155, 745),
    "log_se":         (1255, 815),
    "sw_log1":        (620, 730),
    "sw_log2":        (680, 815),
    "banner":         (1545, 270),
    "door_crates":    (1275, 460),
    "eave_chest":     (1332, 472),
    "wing_base":      (1300, 480),
    "target":         (1317, 660),
    "firepit":        (1375, 715),
    "crystal":        (1902, 285),
    "stone_shrine":   (1780, 320),
    "bank_pine":      (1872, 612),
    "se_cliffs":      (1900, 820),
    "right_cliffs":   (1970, 670),
    "east_pine_band": (1975, 300),
}


def _build() -> Image.Image:
    big = Image.new("L", (HW, HH), 0)
    d = ImageDraw.Draw(big)

    def P(pts):
        return [(x * SX, y * SY) for (x, y) in pts]

    def poly(pts, fill):
        d.polygon(P(pts), fill=fill)

    def ell(cx, cy, rx, ry, fill):
        d.ellipse(P([(cx - rx, cy - ry), (cx + rx, cy + ry)]), fill=fill)

    def rect(x0, y0, x1, y1, fill):
        d.rectangle(P([(x0, y0), (x1, y1)]), fill=fill)

    def circle(cx, cy, r, fill, ry_mul=0.85):
        ell(cx, cy, r, r * ry_mul, fill)

    # ---- walkable base ------------------------------------------------------
    for pts in WHITE_POLYS:
        poly(pts, 255)
    for cx, cy, rx, ry in WHITE_ELLIPSES:
        ell(cx, cy, rx, ry, 255)
    for x0, y0, x1, y1 in WHITE_RECTS:
        rect(x0, y0, x1, y1, 255)

    # ---- blockers -----------------------------------------------------------
    for x0, y0, x1, y1 in BLOCK_RECTS:
        rect(x0, y0, x1, y1, 0)
    for cx, cy, rx, ry in BLOCK_ELLIPSES:
        ell(cx, cy, rx, ry, 0)
    for pts in BLOCK_POLYS:
        poly(pts, 0)
    for i in range(len(RIVER_CENTER) - 1):
        (x0, y0), (x1, y1) = RIVER_CENTER[i], RIVER_CENTER[i + 1]
        steps = max(2, int(math.hypot(x1 - x0, y1 - y0) / 10))
        for s in range(steps + 1):
            t = s / steps
            ell(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, RIVER_RX, RIVER_RY, 0)

    # ---- repaint crossings (roads/bridge/steps over blockers) ---------------
    rect(*STEPS_RECT, 255)
    rect(*SEAM_BRIDGE, 255)
    for cx, cy, r in ROAD_CIRCLES:
        circle(cx, cy, r, 255)
    ell(*RING_CIRCLE, 255)
    ell(EAST_ROAD_CIRCLE[0], EAST_ROAD_CIRCLE[1],
        EAST_ROAD_CIRCLE[2], EAST_ROAD_CIRCLE[2] * 0.85, 255)
    ell(SOUTH_CONNECTOR[0], SOUTH_CONNECTOR[1],
        SOUTH_CONNECTOR[2], SOUTH_CONNECTOR[2] * 0.85, 255)
    for cx, cy, r in BRIDGE_DECK:
        circle(cx, cy, r, 255, ry_mul=1.0)

    # ---- final re-punch so repaints cannot whitewash art props --------------
    for x0, y0, x1, y1 in REBLOCK_RECTS:
        rect(x0, y0, x1, y1, 0)
    for cx, cy, rx, ry in REBLOCK_ELLIPSES:
        ell(cx, cy, rx, ry, 0)

    mask = big.resize((MASK_W, MASK_H), Image.LANCZOS)
    mask = mask.point(lambda v: 255 if v >= 100 else 0).convert("RGB")
    return mask


# ------------------------------------------------------------- verification --
def _load_px(mask_path):
    return Image.open(mask_path).convert("L").load()


def gen_to_world(gx, gy):
    return (gx * GEN_SX - DEF_CX, DEF_CY - gy * GEN_SY)


def world_to_def(wx, wy):
    return (wx + DEF_CX, DEF_CY - wy)


def _mask_cell(px, wx, wy):
    tw, th = WORLD_W / MASK_W, WORLD_H / MASK_H
    fx = wx / tw + MASK_W / 2.0
    fy = wy / th + MASK_H / 2.0
    if not (0 <= fx < MASK_W and 0 <= fy < MASK_H):
        return None
    return int(fx), MASK_H - 1 - int(fy)


def footprint_walkable(px, wx, wy):
    """Mirrors LevelWalkability::is_footprint_walkable (9 pts, radius 14)."""
    tw = WORLD_W / MASK_W
    r = FOOTPRINT_R / tw
    dd = r * math.sqrt(0.5)
    pts = [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r),
           (dd, dd), (-dd, dd), (dd, -dd), (-dd, -dd)]
    for ox, oy in pts:
        cell = _mask_cell(px, wx + ox, wy + oy)
        if cell is None or px[cell[0], cell[1]] < 128:
            return False
    return True


def flood_from(px, seed):
    if px[seed[0], seed[1]] < 128:
        return set()
    seen = {seed}
    q = deque([seed])
    while q:
        x, y = q.popleft()
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nx, ny = x + dx, y + dy
            if 0 <= nx < MASK_W and 0 <= ny < MASK_H and (nx, ny) not in seen \
                    and px[nx, ny] >= 128:
                seen.add((nx, ny))
                q.append((nx, ny))
    return seen


def verify(mask_path):
    px = _load_px(mask_path)
    failures = []

    world_pos = {name: gen_to_world(gx, gy) for name, (gx, gy) in ENTITIES.items()}
    blocked = [n for n, (wx, wy) in world_pos.items()
               if not footprint_walkable(px, wx, wy)]
    if blocked:
        failures.append(f"blocked entities: {blocked}")

    spawn_cell = _mask_cell(px, *world_pos["PlayerSpawn"])
    reach = flood_from(px, spawn_cell)
    unreachable = [n for n, (wx, wy) in world_pos.items()
                   if _mask_cell(px, wx, wy) not in reach]
    if unreachable:
        failures.append(f"unreachable entities: {unreachable}")

    bad_blocks = [n for n, (gx, gy) in BLOCK_CHECKS.items()
                  if footprint_walkable(px, *gen_to_world(gx, gy))]
    if bad_blocks:
        failures.append(f"block-checks walkable: {bad_blocks}")

    white = sum(1 for y in range(MASK_H) for x in range(MASK_W)
                if px[x, y] >= 128)
    print(f"walkable cells: {white} ({100.0 * white / (MASK_W * MASK_H):.1f}%)")
    print(f"reachable component: {len(reach)} cells")
    if failures:
        for f in failures:
            print("FAIL:", f)
        return False
    print(f"all {len(ENTITIES)} entities walkable+reachable; "
          f"{len(BLOCK_CHECKS)} block-checks OK")
    return True


def print_ron_coords():
    print("\n-- def coords for intro.ron (def = gen * 2.56 / 2.5714) --")
    for name, (gx, gy) in ENTITIES.items():
        dx, dy = world_to_def(*gen_to_world(gx, gy))
        print(f"{name:16s} ({dx:7.1f}, {dy:7.1f})")


def main():
    mask_only = "--mask-only" in sys.argv
    out = "assets/levels/hearthstead_crossing_walkmask.png"
    mask = _build()
    mask.save(out, optimize=True)
    print(f"wrote {out} ({MASK_W}x{MASK_H})")
    if not mask_only:
        ok = verify(out)
        print_ron_coords()
        if not ok:
            sys.exit(1)


if __name__ == "__main__":
    main()
