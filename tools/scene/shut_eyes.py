"""Paints the second picture of the wind spirit mother: the same skin with her eyes shut, for her sleep and for a blink.

    python tools/scene/shut_eyes.py

The model has her eyes open, painted on. Here their ink gives way to the skin around them, and in the same places, seen
from the front, two calm arcs are drawn. The other pixels stay as they are.
"""
import pathlib

import numpy as np
import trimesh
from PIL import Image

PROPS = pathlib.Path(__file__).resolve().parents[2] / "assets/scene/props"
NAME = "68_wind_spirit_mother"
INK = np.array([30, 45, 58], np.float32)


def places(mesh, size):
    """For every pixel of the texture where on the model it is, and whether it is used at all. A rim round each piece counts too:
    the graphics card reads a little beyond the edge."""
    at = np.zeros((size, size, 3), np.float32)
    used = np.zeros((size, size), np.uint8)
    uv = mesh.visual.uv * [size, -size] + [0, size]
    for rim in (True, False):
        for face in mesh.faces:
            (ax, ay), (bx, by), (cx, cy) = corners = uv[face]
            area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
            if abs(area) < 1e-9:
                continue
            room = 3 if rim else 1
            low = np.maximum(np.floor(corners.min(0)).astype(int) - room, 0)
            high = np.minimum(np.ceil(corners.max(0)).astype(int) + room + 1, size)
            x, y = np.meshgrid(np.arange(low[0], high[0]) + 0.5, np.arange(low[1], high[1]) + 0.5)
            v = ((x - ax) * (cy - ay) - (cx - ax) * (y - ay)) / area
            w = ((bx - ax) * (y - ay) - (x - ax) * (by - ay)) / area
            if rim:
                # The nearest point of the triangle, as far as two pixels away
                v, w = np.clip(v, 0, 1), np.clip(w, 0, 1)
                over = np.maximum(v + w, 1)
                v, w = v / over, w / over
                px, py = ax + v * (bx - ax) + w * (cx - ax), ay + v * (by - ay) + w * (cy - ay)
                inside = np.hypot(px - x, py - y) < 2.5
            else:
                inside = (v >= 0) & (w >= 0) & (v + w <= 1)
            a, b, c = mesh.vertices[face]
            spot = a + v[..., None] * (b - a) + w[..., None] * (c - a)
            at[low[1]:high[1], low[0]:high[0]][inside] = spot[inside]
            used[low[1]:high[1], low[0]:high[0]][inside] = 1 if rim else 2
    return at, used


def main():
    picture = np.asarray(Image.open(PROPS / f"{NAME}_rgba.png").convert("RGBA")).copy()
    at, used = places(trimesh.load(PROPS / f"{NAME}.glb", force="mesh", process=False), picture.shape[0])
    front = (used > 0) & (at[..., 2] > 0.02) & (at[..., 1] > 0.60) & (at[..., 1] < 0.77) & (np.abs(at[..., 0]) < 0.2)
    colour = picture[..., :3].astype(np.float32)
    dark = front & (used == 2) & (colour.max(2) < 100)
    # The skin round the eyes as a smooth function of the place on the face
    ink = np.zeros(dark.shape, bool)
    boxes = []
    for side in (-1, 1):
        seen = at[dark & (np.sign(at[..., 0]) == side)]
        low, high = np.percentile(seen[:, :2], 2, axis=0), np.percentile(seen[:, :2], 98, axis=0)
        middle, half = (low + high) / 2, (high - low) / 2
        print("eye, seen from the front:", np.round([*middle, *half], 3).tolist())
        boxes.append((side, middle, half))
        ink |= front & (np.hypot((at[..., 0] - middle[0]) / (half[0] + 0.012), (at[..., 1] - middle[1]) / (half[1] + 0.012)) < 1)
    terms = lambda p: np.stack([np.ones(p.shape[:-1])] + [p[..., i] for i in range(3)] + [p[..., i] * p[..., j] for i in range(3) for j in range(i, 3)], -1)
    skin = front & ~ink & (used == 2) & (colour[..., 1] > colour[..., 0] + 25)
    way = np.linalg.lstsq(terms(at[skin].astype(np.float64)), colour[skin], rcond=None)[0]
    colour[ink] = terms(at[ink].astype(np.float64)) @ way

    for side, middle, half in boxes:
        wide, sag, thick = 0.034, 0.013, 0.0068
        x = (at[..., 0] - middle[0]) / wide
        # The face curves away to both sides. From above the outer end would seem to rise, as if she frowned.
        lid = middle[1] - 0.30 * half[1] - sag * (1 - x**2) - 0.012 * side * x
        taper = np.sqrt(np.clip(1 - x**2, 0, 1)) * 0.7 + 0.3
        off = np.abs(at[..., 1] - lid) / (thick * taper)
        stroke = np.clip((1.15 - off) / 0.3, 0, 1) * (np.abs(x) < 1) * front
        colour += (INK - colour) * stroke[..., None]
    picture[..., :3] = np.clip(colour, 0, 255)
    Image.fromarray(picture).save(PROPS / f"{NAME}_asleep_rgba.png", optimize=True)


if __name__ == "__main__":
    main()
