#!/usr/bin/env python3
"""Paints assets/ui/hud_keys.png: every key cap and every action pictogram of the button prompts.

The game shows no text, so an action is a pictogram next to the key that triggers it. All shapes are
strokes and fills on a small grid, turned into paint by their distance to each pixel; nothing but the
standard library is needed. `src/bin/hero3d/prompts.rs` reads the sheet by the same grid:

  y   0..192   key labels, 48 px each, white, in the order of `gizlet_device_input::KEYS`
  y 192..288   caps, 96 px each: see CAPS
  y 288..384   wide caps, 160 px each, the paper slip (192 px), then the four PLACES, 96 px each
  y 384..480   the ink stroke behind the prompts of a menu (1024 px)
  y 480..      pictograms, 96 px each: first all in white with a dark outline, then all as plain masks,
               then Hero's mark for the map

Usage: tools/ui/paint_keys.py [out.png]
"""
import math
import multiprocessing
import struct
import sys
import zlib
from pathlib import Path

SIDE = 1024
TALL = 864
INK = (46, 35, 28)
PAPER = (240, 231, 208)
RIM = (128, 108, 82)
TEAL = (58, 124, 134)
WHITE = (255, 255, 252)


# --- shapes: a stroke is (points, radius), a fill is a closed list of points -------------------------------

def curve(path):
    """Points along an SVG-like path of M, L, H, V, Q and C with absolute coordinates; one list per M."""
    out, words = [], path.replace(",", " ").split()
    i, cmd, p = 0, None, (0.0, 0.0)

    def take(n):
        nonlocal i
        vals = [float(w) for w in words[i:i + n]]
        i += n
        return vals

    while i < len(words):
        if words[i].isalpha():
            cmd, i = words[i], i + 1
            if cmd == "Z":
                out[-1].append(out[-1][0])
                continue
        if cmd == "M":
            p = tuple(take(2))
            out.append([p])
            cmd = "L"
            continue
        if cmd == "L":
            p = tuple(take(2))
            out[-1].append(p)
        elif cmd == "H":
            p = (take(1)[0], p[1])
            out[-1].append(p)
        elif cmd == "V":
            p = (p[0], take(1)[0])
            out[-1].append(p)
        else:
            c = take(4 if cmd == "Q" else 6)
            pts = [p] + [(c[k], c[k + 1]) for k in range(0, len(c), 2)]
            for s in range(1, 13):
                q, t = pts, s / 12
                while len(q) > 1:
                    q = [(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) for a, b in zip(q, q[1:])]
                out[-1].append(q[0])
            p = pts[-1]
    return out


def arc(cx, cy, rx, ry, start, end):
    """Points on an ellipse; degrees, clockwise on the page from the right."""
    n = max(4, int(abs(end - start) / 12))
    turn = [math.radians(start + (end - start) * k / n) for k in range(n + 1)]
    return [(cx + rx * math.cos(a), cy + ry * math.sin(a)) for a in turn]


def to_line(p, a, b):
    dx, dy = b[0] - a[0], b[1] - a[1]
    size = dx * dx + dy * dy
    t = 0.0 if size == 0 else max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / size))
    return math.hypot(p[0] - a[0] - dx * t, p[1] - a[1] - dy * t)


def to_stroke(p, points, r):
    if len(points) == 1:
        return math.hypot(p[0] - points[0][0], p[1] - points[0][1]) - r
    return min(to_line(p, a, b) for a, b in zip(points, points[1:])) - r


def to_fill(p, points):
    inside, near = False, 1e9
    for a, b in zip(points, points[1:] + points[:1]):
        near = min(near, to_line(p, a, b))
        if (a[1] > p[1]) != (b[1] > p[1]) and p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]:
            inside = not inside
    return -near if inside else near


def to_box(p, cx, cy, hw, hh, r):
    qx, qy = abs(p[0] - cx) - hw + r, abs(p[1] - cy) - hh + r
    return math.hypot(max(qx, 0), max(qy, 0)) + min(max(qx, qy), 0) - r


class Drawing:
    """Strokes and fills, and what is cut out of them again."""

    def __init__(self):
        self.add, self.cut = [], []

    def stroke(self, path, r=1.5, cut=False):
        lines = curve(path) if isinstance(path, str) else [path]
        (self.cut if cut else self.add).extend((pts, r) for pts in lines)
        return self

    def fill(self, path, round_by=0.0, cut=False):
        shapes = curve(path) if isinstance(path, str) else [path]
        (self.cut if cut else self.add).extend((pts, -1.0 - round_by) for pts in shapes)
        return self

    def distance(self, p):
        def to(shape):
            pts, r = shape
            return to_stroke(p, pts, r) if r >= 0 else to_fill(p, pts) - (-1.0 - r)

        d = min((to(s) for s in self.add), default=1e9)
        for s in self.cut:
            d = max(d, -to(s))
        return d


# --- key labels: strokes on a grid 14 high --------------------------------------------------------------

LETTERS = {
    "A": "M 0 14 L 4.7 0 L 9.4 14 M 1.7 9.6 H 7.7",
    "B": "M 1 0 V 14 H 5 C 10.2 14 10.2 6.9 5 6.9 H 1 M 1 0 H 4.6 C 9.2 0 9.2 6.9 4.6 6.9",
    "C": "M 9.2 2.6 C 6.6 -1.4 0.5 -0.7 0.5 7 C 0.5 14.7 6.6 15.4 9.2 11.4",
    "D": "M 1 0 V 14 H 3.8 C 11.4 14 11.4 0 3.8 0 H 1",
    "E": "M 8 0 H 1 V 14 H 8 M 1 6.8 H 7",
    "F": "M 8 0 H 1 V 14 M 1 6.9 H 7",
    "G": "M 9.2 2.6 C 6.6 -1.4 0.5 -0.7 0.5 7 C 0.5 15.6 9.4 15.4 9.4 8.4 H 5.8",
    "H": "M 1 0 V 14 M 8.8 0 V 14 M 1 6.8 H 8.8",
    "I": "M 2 0 H 7 M 4.5 0 V 14 M 2 14 H 7",
    "J": "M 7.4 0 V 9.6 C 7.4 15.4 1.4 15.4 0.8 10.8",
    "K": "M 1 0 V 14 M 8.6 0 L 1 8.4 M 3.9 5.4 L 8.9 14",
    "L": "M 1 0 V 14 H 8",
    "M": "M 0.5 14 V 0 L 5.4 8.6 L 10.3 0 V 14",
    "N": "M 1 14 V 0 L 8.8 14 V 0",
    "O": "M 5 0 C 11 0 11 14 5 14 C -1 14 -1 0 5 0",
    "P": "M 1 14 V 0 H 4.8 C 10 0 10 7.8 4.8 7.8 H 1",
    "Q": "M 5 0 C 11 0 11 14 5 14 C -1 14 -1 0 5 0 M 6 10.4 L 9.6 14.6",
    "R": "M 1 14 V 0 H 4.8 C 10 0 10 7.6 4.8 7.6 H 1 M 4.8 7.6 L 8.9 14",
    "S": "M 8.4 2.3 C 6.8 -1.2 1 -0.6 1 3.6 C 1 8 8.8 6 8.8 10.4 C 8.8 14.8 2.2 15.2 0.6 11.4",
    "T": "M 0 0 H 9.4 M 4.7 0 V 14",
    "U": "M 1 0 V 8.8 C 1 15.7 8.8 15.7 8.8 8.8 V 0",
    "V": "M 0 0 L 4.8 14 L 9.6 0",
    "W": "M 0 0 L 2.9 14 L 6 4 L 9.1 14 L 12 0",
    "X": "M 0.4 0 L 9 14 M 9 0 L 0.4 14",
    "Y": "M 0 0 L 4.7 7 L 9.4 0 M 4.7 7 V 14",
    "Z": "M 0.6 0 H 8.7 L 0.5 14 H 8.9",
}
DIGITS = [
    LETTERS["O"],
    "M 1.8 2.6 L 5 0 V 14 M 2 14 H 8",
    "M 0.9 3.6 C 0.9 -1.2 8.6 -1.2 8.6 3.6 C 8.6 7 2 10 0.8 14 H 9",
    "M 1 1.8 C 3 -1 8.4 -0.4 8.4 3.4 C 8.4 6.6 5.6 6.8 4 6.8 C 6 6.8 9 7.2 9 10.4 C 9 15 2 15 0.6 11.8",
    "M 6.6 14 V 0 L 0.4 10 H 9.2",
    "M 8.2 0 H 1.8 L 1.2 6.4 C 4 4.4 9 5.4 9 9.6 C 9 15 2 15 0.6 12",
    "M 7.8 0.4 C 3 1.4 0.8 5.6 0.8 9.4 C 0.8 15.6 9 15.4 9 9.6 C 9 4.6 2 4.4 0.9 9",
    "M 0.6 0 H 9 C 6 4 4 8.6 3.6 14",
    "M 4.9 0 C 0 0 0 6.6 4.9 6.6 C 9.8 6.6 9.8 0 4.9 0 M 4.9 6.6 C -0.8 6.6 -0.8 14 4.9 14 C 10.6 14 10.6 6.6 4.9 6.6",
    "M 9 5 C 7.9 9.4 0.8 9.4 0.8 4.4 C 0.8 -1.4 9 -1.4 9 4.6 C 9 8.6 6.8 13 2 13.6",
]
ARROWS = ["M 5 12.5 V 1.5 M 0.8 5.8 L 5 1.5 L 9.2 5.8", "M 5 1.5 V 12.5 M 0.8 8.2 L 5 12.5 L 9.2 8.2",
          "M 11.5 7 H 0.5 M 4.8 2.8 L 0.5 7 L 4.8 11.2", "M 0.5 7 H 11.5 M 7.2 2.8 L 11.5 7 L 7.2 11.2"]
ENTER = "M 12 2 V 8.4 H 0.8 M 4.6 4.6 L 0.8 8.4 L 4.6 12.2"
SPACE = "M 0 6.6 V 11 H 17 V 6.6"
BACKSPACE = "M 5 2 H 16 V 12 H 5 L 0 7 Z M 8 4.8 L 12.4 9.2 M 12.4 4.8 L 8 9.2"
SIGNS = ["M 1 7.4 H 8.4", "M 1 5.2 H 8.4 M 1 9.4 H 8.4", "M 6 -0.6 H 3 V 14.6 H 6", "M 3 -0.6 H 6 V 14.6 H 3", "M 1.4 0 L 7.8 14",
         "M 4.7 4 V 4.1 M 4.9 11 L 3.8 14.4", "M 4.7 0 V 4", "M 3.4 0 L 5.8 3", "M 4.9 11.6 L 3.6 15", "M 4.7 12.6 V 12.7", "M 7.8 0 L 1.4 14"]
# Escape and Tab are reserved for the system and never shown.
LABELS = list(LETTERS.values()) + DIGITS + ARROWS + [ENTER, SPACE, None, BACKSPACE, None] + SIGNS


# --- pictograms on a grid of 32 x 32 ---------------------------------------------------------------------

def hero(d, x, y, r):
    """Hero: a drop of ink with two eyes."""
    d.fill(arc(x, y, r * 1.04, r * 0.96, 0, 348))
    for side in (-0.30, 0.30):
        d.stroke(f"M {x + side * r} {y - r * 0.30} V {y + r * 0.10}", r * 0.13, cut=True)
    return d


def lantern(d, x, y, s):
    """A stone lantern, `y` being its foot."""
    def at(points):
        return [(x + px * s, y + py * s) for px, py in points]
    d.fill(at([(-1.2, -23), (1.2, -23), (2.2, -20.4), (10, -14.6), (8.6, -12.8), (-8.6, -12.8), (-10, -14.6), (-2.2, -20.4)]), 0.4)
    d.fill(at([(-5.4, -13), (5.4, -13), (4.8, -5.4), (-4.8, -5.4)]), 0.3)
    d.fill(at([(-8, -4.2), (8, -4.2), (5.4, -1.8), (5.8, 0), (-5.8, 0), (-5.4, -1.8)]), 0.4)
    d.fill(at([(-2.3, -11.2), (2.3, -11.2), (2.0, -6.8), (-2.0, -6.8)]), 0.5 * s, cut=True)
    return d


def flame(d, x, y, s, cut=False):
    path = "M 0 -13 C 1 -7.6 8 -4.6 8 2.6 C 8 8.2 4.4 11.6 0 11.6 C -4.4 11.6 -8 8.2 -8 2.6 C -8 -1.6 -5.4 -3.4 -4.8 -7 C -3.4 -5.6 -2.8 -4.4 -2.4 -2.8 C -0.4 -5.6 0.6 -9 0 -13 Z"
    for pts in curve(path):
        d.fill([(x + px * s, y + py * s) for px, py in pts], 0.0, cut)
    return d


def head(d, x, y, angle, size=4.4):
    """An arrow head with its tip at (x, y), pointing along `angle` (degrees, clockwise from the right)."""
    a = math.radians(angle)
    tip = [(size * 0.55, 0.0), (-size * 0.75, -size * 0.92), (-size * 0.75, size * 0.92)]
    return d.fill([(x + px * math.cos(a) - py * math.sin(a), y + px * math.sin(a) + py * math.cos(a)) for px, py in tip], 0.5)


def magnifier(sign):
    d = Drawing().stroke(arc(13.4, 13.4, 8.6, 8.6, 0, 360), 1.6).stroke("M 20.4 20.4 L 26.8 26.8", 2.5)
    return d.stroke(sign, 1.4)


def pictograms():
    jump = hero(Drawing(), 16, 10.6, 7.0).stroke("M 9.6 24.4 L 16 19.8 L 22.4 24.4", 1.6)
    twice = hero(Drawing(), 16, 8.8, 6.6).stroke("M 9.8 22 L 16 17.6 L 22.2 22 M 9.8 28.2 L 16 23.8 L 22.2 28.2", 1.5)
    rise = hero(Drawing(), 16, 9.6, 6.8)
    rise.stroke("M 5.4 21.6 H 20 C 24.6 21.6 24.4 16.6 21.4 17.2 M 8.4 26.4 H 24.4 C 28.4 26.4 28 30.4 25.2 29.8", 1.4)
    chart = Drawing().fill("M 3.6 8.4 L 11.8 5.2 L 20.2 8.4 L 28.4 5.2 V 23.6 L 20.2 26.8 L 11.8 23.6 L 3.6 26.8 Z", 0.8)
    chart.stroke("M 11.8 6.6 V 22.4 M 20.2 9.6 V 25.2", 0.55, cut=True)
    chart.stroke("M 7 20 V 20.1 M 9.4 16.4 V 16.5 M 14.4 14.6 V 14.7 M 17.6 17 V 17.1", 0.85, cut=True)
    chart.stroke("M 22.6 11.6 L 26 15.8 M 26 11.6 L 22.6 15.8", 0.7, cut=True)
    light = flame(flame(Drawing(), 16, 16, 1.14), 16, 22.2, 0.44, cut=True)
    lever = Drawing().stroke("M 5 13.6 L 27 21.4", 2.5).fill("M 16 20.6 L 21.2 28.6 H 10.8 Z", 0.7)
    lever.stroke("M 8.6 14.9 L 9.2 15.1", 0.6, cut=True)
    head(lever.stroke(arc(16, 17.4, 11.6, 11.6, -52, -104), 1.4), 11.4, 6.2, 168)
    log = Drawing().stroke("M 6.6 19.4 H 17.6", 5.2).stroke(arc(6.6, 19.4, 2.7, 2.7, 0, 360), 0.6, cut=True)
    log.stroke("M 12.6 17.2 H 18.6 M 13.6 21.6 H 17", 0.5, cut=True)
    head(log.stroke("M 24.6 19.4 H 27", 1.5), 28.4, 19.4, 0)
    log.stroke("M 4 28 H 25", 0.9)
    twigs = Drawing().stroke("M 5.2 27.6 L 26 18.6 M 6 18.2 L 26.8 27.8", 1.5)
    twigs.stroke("M 11.4 24.9 L 9.4 20.9 M 20.8 20.8 L 24 23.4 M 12.4 21.2 L 16 18.4", 1.0)
    head(twigs.stroke("M 16 13.8 V 7.4", 1.5), 16, 5.0, -90)
    sluice = Drawing().stroke("M 6 6 V 27.4 M 26 6 V 27.4 M 6 6 H 26", 1.4).fill("M 10 9.6 H 22 V 19 H 10 Z", 0.6)
    sluice.stroke("M 16 17 V 12.4 M 13.4 14.4 L 16 11.9 L 18.6 14.4", 0.75, cut=True)
    sluice.stroke("M 9.6 24 Q 11.2 22 12.8 24 Q 14.4 26 16 24 Q 17.6 22 19.2 24 Q 20.8 26 22.4 24", 1.1)
    ink = hero(Drawing(), 17.6, 18.2, 7.8)
    head(ink.stroke(arc(17.0, 17.6, 12.2, 12.2, -40, -168), 1.4), 5.0, 17.4, 98)
    swap = Drawing()
    for x, y, cut in ((9.8, 17, False), (22.2, 17, True)):
        drop = [(x + px, y + py) for px, py in curve("M 0 -7 C 1.6 -3.4 5 -1.4 5 2 C 5 5.2 2.8 7 0 7 C -2.8 7 -5 5.2 -5 2 C -5 -1.4 -1.6 -3.4 0 -7 Z")[0]]
        swap.fill(drop)
        if cut:
            swap.fill([(x + (px - x) * 0.56, y + 0.8 + (py - y) * 0.56) for px, py in drop], 0.0, cut=True)
    head(swap.stroke(arc(16, 11.6, 8.6, 7.2, -156, -40), 1.2), 23.6, 8.4, 52, 3.4)
    head(swap.stroke(arc(16, 22.0, 8.6, 7.2, 24, 140), 1.2), 8.4, 25.4, 232, 3.4)
    resume = Drawing().fill("M 10.6 6.6 L 25.4 16 L 10.6 25.4 Z", 1.8)
    home = lantern(Drawing(), 19, 29, 0.86)
    head(home.stroke("M 14.6 5.6 C 8 5.6 5 10.6 5 17.4", 1.4), 5.0, 19.6, 92)
    back = head(Drawing().stroke("M 10 11.6 H 19.6 C 28.6 11.6 28.6 25 19.6 25 H 12.6", 1.7), 7.4, 11.6, 180, 5.4)
    choose = lantern(Drawing(), 16, 27.6, 0.80)
    head(head(choose, 3.6, 17, 180, 4.0), 28.4, 17, 0, 4.0)
    go = lantern(Drawing(), 16, 30, 0.80)
    head(go.stroke("M 16 2.6 V 5", 1.5), 16, 7.6, 90, 4.2)
    # ReceiveWater: luminous water droplet framed by concentric blessing ripples & crown rays
    bless = Drawing()
    bless.fill("M 16 6.2 C 19.6 11.8 22.0 15.2 22.0 18.4 C 22.0 21.8 19.3 24.4 16 24.4 C 12.7 24.4 10.0 21.8 10.0 18.4 C 10.0 15.2 12.4 11.8 16 6.2 Z")
    bless.fill("M 14.3 15.4 C 13.4 16.9 13.2 18.6 14.0 20.0 C 14.6 18.6 14.9 17.0 14.3 15.4 Z", 0.0, cut=True)
    bless.stroke(arc(16, 23.4, 11.0, 4.6, -15, 195), 1.35)
    bless.stroke("M 7.0 8.6 L 9.8 10.6 M 25.0 8.6 L 22.2 10.6 M 16 2.2 V 4.4", 1.25)
    return [jump, twice, rise, magnifier("M 9.6 13.4 H 17.2 M 13.4 9.6 V 17.2"), magnifier("M 9.6 13.4 H 17.2"), chart, light, lever, log,
            twigs, sluice, ink, swap, resume, home, back, choose, go, bless]


# --- paint ------------------------------------------------------------------------------------------------

def seed(x, y, salt):
    k = (x * 374761393 ^ y * 668265263 ^ salt * 2246822519) & 0xFFFFFFFF
    k = (k ^ k >> 13) * 1274126177 & 0xFFFFFFFF
    return ((k ^ k >> 16) & 0xFFFF) / 65535


def noise(x, y, salt):
    ix, iy = math.floor(x), math.floor(y)
    fx, fy = x - ix, y - iy
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    top = seed(ix, iy, salt) + (seed(ix + 1, iy, salt) - seed(ix, iy, salt)) * fx
    low = seed(ix, iy + 1, salt) + (seed(ix + 1, iy + 1, salt) - seed(ix, iy + 1, salt)) * fx
    return top + (low - top) * fy


def soft(lo, hi, v):
    t = max(0.0, min(1.0, (v - lo) / (hi - lo)))
    return t * t * (3 - 2 * t)


def over(top, alpha, under):
    """`top` with `alpha` over the RGBA colour `under`, straight alpha."""
    a = alpha + under[3] * (1 - alpha)
    if a <= 0:
        return (0, 0, 0, 0)
    return tuple((top[k] * alpha + under[k] * under[3] * (1 - alpha)) / a for k in range(3)) + (a,)


def cut_edge(x, y, salt):
    """How far scissors stray from the line, in pixels."""
    return (noise(x * 0.085, y * 0.085, salt) - 0.5) * 3.4 + (noise(x * 0.31, y * 0.31, salt + 1) - 0.5) * 1.1


def slip(x, y, far, salt, paint=PAPER):
    """A pixel of cut paper: `far(p)` is the distance to its outline."""
    shadow = soft(9.0, -2.0, far((x - 1.0, y - 4.0))) * 0.42
    out = (14, 12, 10, shadow)
    d = far((x, y)) + cut_edge(x, y, salt)
    grain = (noise(x * 0.12, y * 0.12, salt + 2) - 0.5) * 11 + (noise(x * 0.6, y * 0.6, salt + 3) - 0.5) * 7
    tone = tuple(max(0, min(255, c + grain - soft(-9, 0, d) * 14)) for c in paint)
    out = over(RIM, soft(0.6, -0.6, d) * 0.92, out)
    return over(tone, soft(-2.0, -3.4, d), out)


CAPS = ["square", "round", "left shoulder", "right shoulder", "teal", "select", "start", "pad"]
WIDE = ["wide", "teal wide", "slip"]
# The four round buttons of any controller in the order of `POSITIONS`: makers print different letters on
# them, so only the place is shown.
PLACES = [(0, 1), (1, 0), (-1, 0), (0, -1)]


def cap(kind, x, y):
    p = (x, y)
    if kind == "square":
        return slip(x, y, lambda q: to_box(q, 48, 46, 34, 33, 11), 5)
    if kind == "round":
        return slip(x, y, lambda q: math.hypot(q[0] - 48, q[1] - 46) - 34, 15)
    if kind in ("left shoulder", "right shoulder"):
        turn = -1 if kind[0] == "l" else 1
        def far(q):
            # Round on the outer upper corner like the shoulder of a handheld
            qx, qy = (q[0] - 48) * turn, q[1] - 46
            r = 26 if qx > 0 and qy < 0 else 9
            return to_box((qx, qy), 0, 0, 37, 28, r)
        return slip(x, y, far, 25 if turn < 0 else 35)
    if kind == "teal":
        d = math.hypot(x - 48, y - 48) - 38 + cut_edge(x, y, 45) * 0.5
        wash = (noise(x * 0.07, y * 0.07, 46) - 0.5) * 20
        return tuple(c + wash for c in TEAL) + (soft(0.8, -0.8, d),)
    if kind in ("select", "start"):
        # Both little buttons in the middle of a handheld; the one that is meant stands out.
        out = (0, 0, 0, 0)
        for side, name in ((-1, "select"), (1, "start")):
            a, b = (48 + side * 21 - 9, 52), (48 + side * 21 + 9, 40)
            d = to_line(p, a, b) - (13 if name == kind else 8.5)
            if name == kind:
                out = over((14, 12, 10), soft(8, -2, to_line((x - 1, y - 4), a, b) - 13) * 0.42 * (1 - out[3]), out)
                out = over(RIM, soft(0.8, -0.8, d), out)
                out = over(PAPER, soft(-1.8, -3.2, d + cut_edge(x, y, 55) * 0.4), out)
            else:
                out = over(INK, soft(0.8, -0.8, d) * 0.75, out)
                out = over((176, 166, 146), soft(-1.8, -3.0, d) * 0.9, out)
        return out
    # The directional pad, with left and right standing out
    far = lambda q: min(to_box(q, 48, 46, 36, 13, 6), to_box(q, 48, 46, 13, 36, 6))
    out = slip(x, y, far, 65)
    for side in (-1, 1):
        arrow = [(48 + side * 31, 46), (48 + side * 20, 39), (48 + side * 20, 53)]
        out = over(TEAL, soft(0.7, -0.7, to_fill(p, arrow) - 1.0), out)
    return out


def wide(kind, x, y):
    if kind == "wide":
        return slip(x, y, lambda q: to_box(q, 80, 46, 66, 33, 11), 75)
    if kind == "teal wide":
        d = to_box((x, y), 80, 48, 62, 38, 38) + cut_edge(x, y, 85) * 0.5
        wash = (noise(x * 0.07, y * 0.07, 86) - 0.5) * 20
        return tuple(c + wash for c in TEAL) + (soft(0.8, -0.8, d),)
    return slip(x, y, lambda q: to_box(q, 96, 46, 84, 39, 21), 95)


def place(index, x, y):
    """The four round buttons of a controller, the meant one large and teal."""
    out = (0, 0, 0, 0)
    for k, (dx, dy) in sorted(enumerate(PLACES), key=lambda each: each[0] == index):
        cx, cy = 48 + dx * 21, 46 + dy * 21
        d = math.hypot(x - cx, y - cy)
        if k == index:
            out = over((14, 12, 10), soft(24, 13, math.hypot(x - cx - 1, y - cy - 4)) * 0.42 * (1 - out[3]), out)
            out = over(PAPER, soft(0.8, -0.8, d - 18 + cut_edge(x, y, 57) * 0.4), out)
            out = over(TEAL, soft(0.8, -0.8, d - 14), out)
        else:
            out = over(INK, soft(0.8, -0.8, d - 9.5) * 0.80, out)
            out = over((190, 180, 158), soft(0.8, -0.8, d - 6.5) * 0.95, out)
    return out


def hero_mark(x, y):
    """Hero as a drop of ink with two eyes, cut out of paper."""
    drop = curve("M 46 14 C 49 24 60 27 68 36 C 80 50 74 78 48 78 C 22 78 16 50 28 36 C 34 29 44 27 46 14 Z")[0]
    far = lambda q: to_fill(q, drop)
    out = (14, 12, 10, soft(12.0, -2.0, far((x - 1.0, y - 5.0)) - 5.0) * 0.40)
    d = far((x, y))
    paper = d - 6.0 + cut_edge(x, y, 111) * 0.7
    out = over(RIM, soft(0.7, -0.7, paper) * 0.92, out)
    out = over(PAPER, soft(-1.4, -2.8, paper), out)
    # The brush leaves the ink a little lighter towards the light.
    wash = soft(26, 0, math.hypot(x - 38, y - 42)) * 26 + (noise(x * 0.10, y * 0.10, 112) - 0.5) * 9
    out = over(tuple(max(0, c + wash) for c in (30, 32, 38)), soft(0.8, -0.8, d), out)
    for side in (-1, 1):
        eye = to_line((x, y), (48 + side * 9.0, 47), (48 + side * 9.0, 54)) - 3.9
        out = over((250, 246, 232), soft(0.8, -0.8, eye), out)
    return out


def stroke_of_ink(x, y):
    """One dry stroke of a broad brush."""
    bristle = (noise(y * 0.55, 3.0, 101) - 0.5) * 2
    left = 26 + bristle * 16 + abs(y - 48) * 0.25
    right = 976 + bristle * 40 - abs(y - 48) * 0.5
    edge = 38 + (noise(x * 0.012, y * 0.02, 102) - 0.5) * 8 + (noise(x * 0.09, 1.0, 103) - 0.5) * 2.4
    body = soft(1.6, -1.6, abs(y - 48) - edge) * soft(left - 5, left + 5, x) * soft(right + 9, right - 9, x)
    dry = 1 - soft(0.52, 0.74, noise(x * 0.018, y * 0.62, 104)) * soft(right - 330, right - 10, x) * 0.85
    grain = (noise(x * 0.03, y * 0.45, 105) - 0.5) * 12
    return tuple(max(0, c + grain) for c in (33, 26, 22)) + (body * dry * 0.90,)


def region(job):
    """Paints one part of the sheet: (left, top, width, height, rows of RGBA bytes)."""
    what, index, left, top, width, height = job
    rows = []
    shapes = pictograms() if what == "act" else None
    for y in range(height):
        row = bytearray()
        for x in range(width):
            px, py = x + 0.5, y + 0.5
            if what == "label":
                lines = curve(LABELS[index])
                wide_by = max(p[0] for l in lines for p in l) + min(p[0] for l in lines for p in l)
                scale = 24 / 14 if index not in (41, 43) else 24 / 17
                p = ((px - 24) / scale + wide_by / 2, (py - 24) / scale + 7)
                d = min(to_stroke(p, l, 1.32 if index not in (41, 43) else 1.15) for l in lines) * scale
                c = WHITE + (soft(0.75, -0.75, d),)
            elif what == "cap":
                c = cap(CAPS[index], px, py)
            elif what == "wide":
                c = wide(WIDE[index], px, py)
            elif what == "place":
                c = place(index, px, py)
            elif what == "ink":
                c = stroke_of_ink(px + left, py)
            elif what == "mark":
                c = hero_mark(px, py)
            else:
                d = shapes[index].distance(((px - 48) / 2.7 + 16, (py - 48) / 2.7 + 16)) * 2.7
                rim = shapes[index].distance(((px - 48.6) / 2.7 + 16, (py - 50.4) / 2.7 + 16)) * 2.7
                plain = WHITE + (soft(0.75, -0.75, d),)
                c = over(INK, soft(4.6, 3.0, d), (12, 10, 8, soft(9.0, 1.0, rim) * 0.40))
                c = over(WHITE, plain[3], c)
                row.extend(int(max(0, min(255, round(v)))) for v in (*c[:3], c[3] * 255, *plain[:3], plain[3] * 255))
                continue
            row.extend(int(max(0, min(255, round(v)))) for v in (*c[:3], c[3] * 255))
        rows.append(bytes(row))
    return job, rows


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2] / "assets/ui/hud_keys.png"
    acts = len(pictograms())
    jobs = [("label", k, k % 21 * 48, k // 21 * 48, 48, 48) for k, label in enumerate(LABELS) if label]
    jobs += [("cap", k, k * 96, 192, 96, 96) for k in range(len(CAPS))]
    jobs += [("wide", 0, 0, 288, 160, 96), ("wide", 1, 160, 288, 160, 96), ("wide", 2, 320, 288, 192, 96)]
    jobs += [("place", k, 512 + k * 96, 288, 96, 96) for k in range(len(PLACES))]
    jobs += [("ink", 0, x, 384, 64, 96) for x in range(0, SIDE, 64)]
    jobs += [("act", k, k % 10 * 96, 480 + k // 10 * 96, 96, 96) for k in range(acts)]
    jobs += [("mark", 0, 2 * acts % 10 * 96, 480 + 2 * acts // 10 * 96, 96, 96)]
    sheet = [bytearray(SIDE * 4) for _ in range(TALL)]
    with multiprocessing.Pool() as pool:
        for (what, index, left, top, width, _), rows in pool.imap_unordered(region, jobs):
            for y, row in enumerate(rows):
                if what == "act":
                    painted = b"".join(row[k:k + 4] for k in range(0, len(row), 8))
                    mask = b"".join(row[k + 4:k + 8] for k in range(0, len(row), 8))
                    sheet[top + y][left * 4:(left + width) * 4] = painted
                    top2 = 480 + (index + acts) // 10 * 96
                    left2 = (index + acts) % 10 * 96
                    sheet[top2 + y][left2 * 4:(left2 + width) * 4] = mask
                else:
                    sheet[top + y][left * 4:(left + width) * 4] = row

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    pixels = b"".join(b"\0" + bytes(row) for row in sheet)
    header = struct.pack(">IIBBBBB", SIDE, TALL, 8, 6, 0, 0, 0)
    out.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(pixels, 9)) + chunk(b"IEND", b""))
    print(f"{out}: {acts} pictograms, {len(jobs)} regions")


if __name__ == "__main__":
    main()
