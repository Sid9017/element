"""Lays the curled fern (#96) out as the bridge it becomes, and paints its dry tip green.

The generated model shows the fern half dry, its tip rolled up in the X-Z plane. The game stores the *settled* bridge and rolls
it up again itself (`gorge_motion.rs`), so the roll has to come out of the mesh: every point keeps its distance from the stem
while the stem is laid out straight. The bud at the very end stays rolled, it hooks into the stone on the far bank.
"""
import numpy as np

# Middle of the stem as (along, up), read off the side view of a model that is SPAN long. Root first.
SPAN = 1.98578
STEM = np.array([(0.0, 0.03), (0.1, 0.06), (0.2, 0.14), (0.3, 0.22), (0.4, 0.30), (0.5, 0.35), (0.6, 0.385), (0.8, 0.425),
                 (1.0, 0.42), (1.2, 0.385), (1.4, 0.35), (1.6, 0.33)])
ROLL = np.array([(1.6, 0.33), (1.7, 0.337), (1.8, 0.372), (1.87, 0.43), (1.915, 0.50), (1.937, 0.60), (1.927, 0.70),
                 (1.885, 0.79), (1.82, 0.857), (1.73, 0.893), (1.65, 0.873), (1.595, 0.82), (1.572, 0.75), (1.585, 0.68),
                 (1.625, 0.632), (1.68, 0.607)])
BUD, BUD_RADIUS = np.array([1.728, 0.682]), 0.102
LOW = 0.45  # how much of its height the stem keeps on the near bank
HALF = 0.062  # half of its thickness there
STALK = 0.05  # half of the width of the stem in the roll
WIDTH = 2.8 / 7.0


def _dense(path, count):
    """Evenly spaced points of a smooth curve through `path`."""
    t = np.r_[0.0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    slope = np.gradient(path, t, axis=0)
    at = np.linspace(0.0, t[-1], count * 4)
    i = np.clip(np.searchsorted(t, at, side="right") - 1, 0, len(t) - 2)
    h = (t[i + 1] - t[i])[:, None]
    u = ((at - t[i])[:, None]) / h
    fine = ((1 + 2 * u) * (1 - u) ** 2 * path[i] + u * (1 - u) ** 2 * h * slope[i]
            + u * u * (3 - 2 * u) * path[i + 1] + u * u * (u - 1) * h * slope[i + 1])
    far = np.r_[0.0, np.cumsum(np.linalg.norm(np.diff(fine, axis=0), axis=1))]
    even = np.linspace(0.0, far[-1], count)
    return np.column_stack([np.interp(even, far, fine[:, k]) for k in (0, 1)]), even


def unroll(points):
    """`points` are `(along, across, up)`, root first, standing on the ground. Returns them laid out, one long, and how far
    along the bridge each one is, `0..1`."""
    pts = np.array(points, dtype=np.float64)
    scale = SPAN / np.ptp(pts[:, 0])
    x, y, z = (pts[:, 0] - pts[:, 0].min()) * scale, pts[:, 1] * scale, (pts[:, 2] - pts[:, 2].min()) * scale
    assert z[x > 1.5].max() > 0.8 > z[x < 0.5].max() + 0.2, "the root has to be at the low end of X"

    along, up = x.copy(), np.empty_like(z)
    rolled = (x > 1.6) | (z > 0.55)
    # Near bank: the stem comes down to an easy slope, and the root clump under it is pressed together with it.
    mid = np.interp(x, STEM[:, 0], STEM[:, 1])
    under = np.maximum(mid - HALF, 0.012)
    low_under = np.maximum(mid * LOW - HALF, 0.006)
    up = np.where(z > under, low_under + (z - under), z * low_under / under)

    line, far = _dense(ROLL, 900)
    ahead = np.gradient(line, far, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1)[:, None]
    inward = np.column_stack([-ahead[:, 1], ahead[:, 0]])
    side = np.column_stack([x, z])
    bud = rolled & (np.linalg.norm(side - BUD, axis=1) < BUD_RADIUS)
    band = np.flatnonzero(rolled & ~bud)
    for chunk in np.array_split(band, max(1, len(band) // 2000)):
        gap = np.linalg.norm(side[chunk, None] - line[None], axis=2)
        k = gap.argmin(axis=1)
        off = side[chunk] - line[k]
        along[chunk] = 1.6 + far[k] + (off * ahead[k]).sum(axis=1)
        up[chunk] = (off * inward[k]).sum(axis=1)
    off = side[bud] - line[-1]
    along[bud] = 1.6 + far[-1] + off @ ahead[-1]
    up[bud] = off @ inward[-1]
    # The far end comes down to the stone there.
    start, end = STEM[-1, 1] * LOW, 0.05
    t = np.clip((along - 1.6) / far[-1], 0.0, 1.0)
    up[rolled] += start + (end - start) * t[rolled]
    # Fronds that were folded into the roll open out flat, nearly as wide as their neighbours. The stem keeps its own width.
    out = np.abs(y)
    middle = 0.5 * (STEM[-1, 1] * LOW + 0.05)
    steps = np.linspace(0.0, 1.0, 15)
    reach = np.array([np.percentile(out[rolled & ~bud & (np.abs(t - s) < 0.06)], 97) for s in steps])
    reach = np.convolve(np.pad(reach, 2, mode="edge"), np.ones(5) / 5, mode="valid")
    want = np.interp(t, [0.0, 1.0], [max(reach[0], 0.42), 0.26])
    ease = np.clip(t / 0.12, 0.0, 1.0)
    grow = 1.0 + ease * (np.maximum((want - STALK) / np.maximum(np.interp(t, steps, reach) - STALK, 0.02), 1.0) - 1.0)
    frond = rolled & ~bud & (out > STALK)
    y[frond] = np.sign(y[frond]) * (STALK + (out[frond] - STALK) * grow[frond])
    flat = 1.0 - 0.55 * ease * np.clip((out - STALK) / 0.03, 0.0, 1.0)
    up[frond] = middle + (up[frond] - middle) * flat[frond]

    length = np.ptp(along)
    y *= WIDTH * length / np.ptp(y)
    share = (along - along.min()) / length
    return np.column_stack([share - 0.5, y / length, (up - up.min()) / length]), share


def share_of_texels(uv, faces, share, size):
    """How far along the bridge the piece is that each dot of the texture is painted on, `-1` where there is none."""
    out = np.full((size, size), -1.0, dtype=np.float32)
    corners = uv[faces] * size - 0.5
    for tri, s in zip(corners, share[faces].mean(axis=1)):
        lo = np.clip(np.floor(tri.min(axis=0)).astype(int) - 1, 0, size - 1)
        hi = np.clip(np.ceil(tri.max(axis=0)).astype(int) + 1, 0, size - 1)
        gx, gy = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
        a, b, c = tri
        det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
        if abs(det) < 1e-9:
            continue
        u = ((gx - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (gy - a[1])) / det
        v = ((b[0] - a[0]) * (gy - a[1]) - (gx - a[0]) * (b[1] - a[1])) / det
        inside = (u > -0.35) & (v > -0.35) & (u + v < 1.35)
        out[gy[inside], gx[inside]] = s
    return out


def freshen(rgb, share):
    """Gives the dry end the greens of the fronds near the root, keeping its light, veins and brush strokes."""
    out = rgb.copy()
    fresh = (share > 0.16) & (share < 0.38)
    green = rgb[fresh].mean(axis=0)
    steps = np.linspace(0.16, 1.0, 29)
    means = []
    for s in steps:
        near = np.abs(share - s) < 0.035
        means.append(rgb[near].mean(axis=0) if near.sum() > 50 else means[-1])
    on = share > 0.16
    local = np.column_stack([np.interp(share[on], steps, np.array(means)[:, k]) for k in range(3)])
    weight = np.clip((share[on] - 0.2) / 0.2, 0.0, 1.0)[:, None]
    shade = rgb[on] / np.maximum(local, 1e-3)
    out[on] = rgb[on] * (1 - weight) + np.clip(green * (0.35 + 0.65 * shade), 0.0, 1.0) * weight
    return out
