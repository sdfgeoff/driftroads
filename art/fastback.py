"""Rebuild the 06 Fastback Tuner in Blender 5.2. See README.md for CLI."""

import bpy
import runpy
import sys
import pathlib
from mathutils import Vector as V, Quaternion
from math import sin, cos, pi, tau, radians

root = pathlib.Path(__file__).resolve().parents[1]
out = root / "target" / "vehicle"
out.mkdir(parents=True, exist_ok=True)
args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
game = "game" in args
quality = 2 if game else 4
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.context.preferences.filepaths.save_version = 0
scene = bpy.context.scene
scene.render.fps = 30
scene.frame_start = 1
scene.frame_end = 121

# Coordinates in the source are GLTF metres (+Z nose, Y up). Transform to Blender only at assembly.
X = V((1, 0, 0))
Y = V((0, 1, 0))
Z = V((0, 0, 1))


def xyz(x, y, z):
    return V((x, y, z))


def to_bl(p):
    return (p.x, -p.z, p.y)


def mix(a, b, t):
    return a + (b - a) * t


def clamp(t):
    return min(1, max(0, t))


def ease(t):
    return (3 - 2 * clamp(t)) * clamp(t) ** 2


def ramp(a, b, x):
    return ease((x - a) / (b - a))


def sample(a, b, n):
    return [mix(a, b, i / n) for i in range(n + 1)]


def linear(t, keys):
    for (a, b), (c, d) in zip(keys, keys[1:]):
        if t <= c:
            return mix(b, d, clamp((t - a) / (c - a)))
    return keys[-1][1]


def hermite(x, keys):
    # Piecewise cubic with monotone tangents to avoid overhang on tight body stations.
    for k in range(len(keys) - 1):
        a, p = keys[k]
        b, q = keys[k + 1]
        if x <= b:
            t = clamp((x - a) / (b - a))
            m = (q - p) / (b - a)
            r = (p - keys[k - 1][1]) / (a - keys[k - 1][0]) if k else m
            l = (keys[k + 2][1] - q) / (keys[k + 2][0] - b) if k + 2 < len(keys) else m
            pp = 0 if r * m <= 0 else 2 * r * m / (r + m)
            qq = 0 if l * m <= 0 else 2 * l * m / (l + m)
            return mix(p, q, ease(t)) + (t * (t - 1)) * ((t - 1) * pp + t * qq) * (b - a)
    return keys[-1][1]


def material(name, hexcode, metal=0.0, rough=0.35, emit=0.0, alpha=1.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bs = m.node_tree.nodes.get("Principled BSDF").inputs
    col = [(v / 255) ** 2.2 for v in bytes.fromhex(hexcode)] + [1.0]
    m.diffuse_color = col
    bs["Base Color"].default_value = col
    bs["Metallic"].default_value = metal
    bs["Roughness"].default_value = rough
    if name.startswith("Paint"):
        bs["Coat Weight"].default_value = 0.52
        bs["Coat Roughness"].default_value = 0.11
    if emit:
        bs["Emission Color"].default_value = col
        bs["Emission Strength"].default_value = emit
    if alpha < 1:
        bs["Alpha"].default_value = alpha
        m.surface_render_method = "BLENDED"
        m.use_transparency_overlap = False
    return m


upper = material("Paint.Periwinkle", "8c9cde", 0.72, 0.21)
mid = material("Paint.Iris", "7658be", 0.68, 0.235)
base = material("Paint.Ultraviolet", "552284", 0.65, 0.26)
lip = material("Paint.Plum", "33154f", 0.55, 0.3)
glass = material("Glass.Smoke", "1e3442", 0.21, 0.115, alpha=0.76)
black = material("Rubber.Seals", "0b0e15", 0.09, 0.54)
gloss = material("Piano.Black", "121424", 0.42, 0.19)
carbon = material("Carbon", "252532", 0.41, 0.32)
metal = material("Alloy.Graphite", "565371", 0.85, 0.28)
chrome = material("Alloy.Milled", "a2adb8", 0.94, 0.17)
bronze = material("Alloy.Titanium", "dc9253", 0.69, 0.29)
cyan = material("Stripe.Cyan", "0bebff", 0.3, 0.26, 0.36)
pink = material("Stripe.Pink", "fb1d8b", 0.32, 0.24, 0.24)
red = material("Tail.Ruby", "ff0a35", 0.03, 0.2, 3.0)
hot = material("Tail.Core", "ff5141", 0.04, 0.14, 5.0)
jet = material("Jet.Ion", "19ddff", 0.2, 0.22, 2.0)
head = material("Headlight.Projector", "fff0da", 0.09, 0.16, 4.0)
amber = material("Marker.Amber", "ff831d", 0.2, 0.23, 2.0)
teal = material("Dash.Ice", "39efff", 0.04, 0.3, 1.6)
white = material("Dash.Pearl", "cbdef7", 0.03, 0.4, 1.0)
seat = material("Alcantara", "343345", 0.04, 0.79)
trim = material("Upholstery", "1a1b27", 0.01, 0.55)
accent = material("Leather.Plum", "52285d", 0.01, 0.42)
warning = material("Dash.Scarlet", "ee2d49", 0.03, 0.42, 0.8)
darkred = material("Optics.Crimson", "590924", 0.45, 0.16)
# Keep related assemblies separate in the authoring file. Bake each rigid assembly in the game.
parts = {}
seams = []


def stitching(path):
    # Record the assembly while the path is still in vehicle coordinates.
    # maps.py projects onto the UVs of the final, unwrapped upholstery.
    owner = next(name for name, value in parts.items() if value is batch)
    seams.append((owner, path))


pivot = {"Steering": xyz(-0.43, 0.234, 0.265)}
poses = {"Steering": (Z, -28)}
for s, label in [(-1, "L"), (1, "R")]:
    pivot["Door." + label] = xyz(s * 1.015, 0.107, 1.04)
    poses["Door." + label] = (Y, -s * 62)
    pivot["Lamp." + label] = xyz(s * 0.795, 0.196, 1.77)
    poses["Lamp." + label] = (X, -28)


def part(name):
    global batch
    if game and name not in pivot:
        name = "Body"
    batch = parts.setdefault(name, ([], [], [], []))


def mesh(vertices, faces, mat, smooth=False, normal=None):
    vs, fs, ms, ss = batch
    vs0 = len(vs)
    vertices = [V(v) for v in vertices]
    vs.extend(vertices)
    for f in faces:
        if normal is not None:
            a, b, c = [vertices[i] for i in f[:3]]
            if (b - a).cross(c - a).dot(normal) < 0:
                f = f[::-1]
        fs.append(tuple(vs0 + i for i in f))
        ms.append(mat)
        ss.append(smooth)


def poly(v, m, n=None):
    mesh(v, [list(range(len(v)))], m, False, n)


def grid(rows, mat, n=None, smooth=True):
    u = len(rows[0])
    f = []
    for j in range(len(rows) - 1):
        for i in range(u - 1):
            a = j * u + i
            f.append([a, a + 1, a + 1 + u, a + u])
    mesh([v for row in rows for v in row], f, mat, smooth, n)


def basis(n):
    n = V(n).normalized()
    a = X if abs(n.x) < 0.99 else Y
    b = n.cross(a).normalized()
    return b.cross(n).normalized(), b


def tube(path, r, mat, res=6, loop=False):
    path = list(map(V, path))
    rows = []
    if game and r < 0.015:
        res = min(4, res)
    old = None
    for i, p in enumerate(path):
        n = (
            path[(i + 1) % len(path) if loop else min(len(path) - 1, i + 1)]
            - path[i - 1 if loop else max(i - 1, 0)]
        ).normalized()
        b = n.cross(old).normalized() if old is not None and abs(old.dot(n)) < 0.99 else basis(n)[1]
        a = b.cross(n).normalized()
        old = a
        rows.append([p + r * (cos(t) * a + sin(t) * b) for t in sample(0, tau, res)])
    grid(rows + ([rows[0]] if loop else []), mat)
    if not loop:
        poly(rows[0][:-1][::-1], mat)
        poly(rows[-1][:-1], mat)


def ring(p, n, r1, r2, mat, res=24, depth=0, aspect=1.0):
    a, b = basis(n)

    def circle(r, d):
        return [p + n * d + r * (a * cos(t) + b * aspect * sin(t)) for t in sample(0, tau, res)]

    if r2 == 0:
        poly(circle(r1, 0)[:-1], mat, n)
    else:
        grid([circle(r1, 0), circle(r2, depth)], mat)


def capsule(w, h, r, k):
    r = min(r, w * 0.5, h * 0.5)
    return [
        (x * (w / 2 - r) + r * cos(t), y * (h / 2 - r) + r * sin(t))
        for j, (x, y) in enumerate([(1, 1), (-1, 1), (-1, -1), (1, -1)])
        for t in sample(j * pi / 2, (j + 1) * pi / 2, k)
    ]


def box(p, size, m, r=0, axis=Z, up=Y, k=1):
    w, h, d = size
    p = V(p)
    if r > 0 and not game:
        k = max(k, 5)
    elif game and r:
        k = 2 if r > 0.014 else 1
    c = V(axis).normalized()
    a = V(up).cross(c).normalized()
    b = c.cross(a)
    xy = (
        capsule(w, h, r, k)
        if r
        else [(w / 2, h / 2), (-w / 2, h / 2), (-w / 2, -h / 2), (w / 2, -h / 2)]
    )
    n = len(xy)
    if r > 0.018 or (not game and min(size) > 0.017):
        bevel = min(0.008, d * 0.19, w * 0.12, h * 0.12)
        if r:
            bevel = min(bevel, r * 0.7)
        rows = []
        for t in sample(0, pi / 2, 1 if game else 4):
            inset = bevel * (1 - cos(t))
            shape = (
                capsule(w - 2 * inset, h - 2 * inset, r - inset, k)
                if r
                else [(x * (1 - inset * 2 / w), y * (1 - inset * 2 / h)) for x, y in xy]
            )
            rows.append([p + a * x + b * y + c * (d / 2 - bevel + bevel * sin(t)) for x, y in shape])
        back = [[v - c * 2 * ((v - p).dot(c)) for v in row] for row in reversed(rows)]
        grid([row + [row[0]] for row in back + rows], m, smooth=bool(r))
        poly(back[0], m, -c)
        poly(rows[-1], m, c)
        return
    rows = [[p + a * x + b * y + c * z for x, y in xy] for z in (-d / 2, d / 2)]
    mesh(
        rows[0] + rows[1],
        [[j, (j + 1) % n, n + (j + 1) % n, n + j] for j in range(n)]
        + [list(range(n))[::-1], list(range(n, 2 * n))],
        m,
    )


def ellipsoid(p, r, m, N=12, M=7):
    if not game:
        N *= 3
        M *= 2
    grid(
        [
            [
                p + xyz(r[0] * cos(t) * cos(u), r[1] * sin(u), r[2] * sin(t) * cos(u))
                for t in sample(0, -tau, N)
            ]
            for u in sample(-1.5705, 1.5705, M)
        ],
        m,
    )


def strip(path, width, mat):
    grid([[p, p + width] for p in path], mat)


# Sweep the lower shell around an actual empty cabin. Shoulder and rocker
# stations diverge on approach to the intakes and tail.
for side, x in [("L", -0.608), ("R", -0.252)]:
    pivot["Needle." + side] = xyz(x, 0.384, 0.529)
    poses["Needle." + side] = (Z, -114)
pivot["Wing"] = xyz(0, 0.613, -2.23)
poses["Wing"] = (X, 19)


def width(z):
    return (
        1.10
        + 0.144 * ramp(-0.12, -1.39, z)
        - 0.045 * ramp(-1.94, -2.36, z)
        + 0.049 * ramp(0.54, 1.62, z)
        - 0.102 * ramp(1.91, 2.44, z)
    )


def high(z):
    return (
        0.285
        + 0.073 * ramp(-0.14, -1.18, z)
        - 0.084 * ramp(-1.61, -2.36, z)
        - 0.207 * (max(0, z - 0.84) / 1.58) ** 2
    )


def belt(z):
    return (
        0.147
        - 0.018 * ramp(-0.2, -1.38, z)
        - 0.032 * ramp(-1.95, -2.36, z)
        - 0.126 * (max(0, z - 0.98) / 1.44) ** 2
    )


def edge(z):
    return (
        0.29
        + 0.066 * ramp(-0.29, -1.22, z)
        - 0.087 * ramp(-1.52, -2.36, z)
        - 0.206 * (max(0, z - 0.90) / 1.52) ** 2
    )


def corner(z):
    return 0.847 - 0.031 * ramp(0.49, 1.2, z) - 0.034 * ramp(-1.12, -1.65, z)


rear_join, front_join = -2.095, 2.22
rear = -2.36
front = 2.42
aft = -1.62
fore = 1.16
d0 = -0.44
d1 = 1.04


def surface(z, t):
    w = width(z)
    b = belt(z)
    h = high(z)
    if z > 1.82:
        h = max(h, b + 0.07)
    recess = 0.118 * ramp(-1.29, -0.66, z) * (1 - ramp(-0.33, 1.37, z))
    # The crease follows a continuous shoulder over the opening. Below
    # it the quarter panel turns inwards towards a broad, inset sill.
    taper = ramp(-1.52, -0.69, z) * ramp(1.43, -0.15, z)
    points = [
        (0, (corner(z), edge(z))),
        (0.18, (mix(corner(z), w, 0.34), h + 0.011)),
        (0.34, (mix(corner(z), w, 0.65), h - 0.002)),
        (0.48, (mix(corner(z), w, 0.88), h - 0.034)),
        (0.59, (w - 0.009, b + 0.026)),
        (0.64, (w, b)),
        (0.72, (w - 0.006 - 0.011 * taper, b - 0.075 - 0.018 * ramp(0.7, -0.82, z))),
        (0.84, (w - 0.032 - recess, -0.174)),
        (0.90, (w - 0.068 - recess, -0.25)),
        (0.94, (w - 0.099 - recess * 0.65, -0.282)),
        (1, (w - 0.148, -0.347 + 0.015 * ramp(-1.45, -0.3, z))),
    ]
    return xyz(hermite(t, [(q, p[0]) for q, p in points]), hermite(t, [(q, p[1]) for q, p in points]), z)


def side(z, t):
    return surface(z, t) * xyz(s, 1, 1)


def deck(z, x):
    u = x / corner(z)
    return xyz(s * x, edge(z) + 0.027 * (1 - u * u), z)


def roof(z):
    return hermite(
        z,
        [
            (aft, 0.317),
            (-1.31, 0.420),
            (-0.63, 0.592),
            (-0.41, 0.641),
            (-0.23, 0.671),
            (0.06, 0.691),
            (0.27, 0.682),
            (0.43, 0.653),
            (0.57, 0.607),
            (0.94, 0.412),
            (fore, 0.29),
        ],
    )


def cabin(z, u=1):
    # Collapse exactly onto the hood and deck rails at both ends.
    fade = ramp(aft, -1.36, z) * ramp(fore, 0.97, z)
    crown = roof(z) - edge(z)
    crown -= mix(roof(aft) - edge(aft), roof(fore) - edge(fore), clamp((z - aft) / (fore - aft))) * (
        1.0 - fade
    )
    return xyz(
        s * (corner(z) - 0.49 * crown) * u, edge(z) + crown + mix(0.027, 0.056, fade) * (1 - u**2), z
    )


def window(z, t):
    bow = 0.044 * ramp(aft, -0.68, z) * ramp(fore, 0.36, z)
    # Bow the rear quarter light into a rounded point and rake the B pillar.
    z += 0.12 * (2 * t - 1) ** 2 * ramp(aft, -1.0, z) * ramp(d0, -1.0, z)
    z -= 0.098 * t * ramp(-1.0, d0, z) * ramp(d1, d0, z)
    return side(z, 0).lerp(cabin(z), t) + X * s * bow * sin(t * pi)


def skin_steps():
    ts = [0, 0.18, 0.34, 0.48, 0.59, 0.64, 0.72, 0.84, 0.90, 0.94, 1]
    return [x for t, u in zip(ts, ts[1:]) for x in sample(t, u, 2 if game else 5)[:-1]] + [ts[-1]]


def body_range(a, b, count, door=False):
    zs = sample(a, b, count * quality)
    # Leave the last stretch of each flank to the wraparound surface.
    join = rear_join if a == rear else front_join if b == front else None
    if join == front_join:
        zs = sample(join, b, quality * 4)
    elif join == rear_join:
        zs = sample(a, join, quality * 4) + sample(join, b, quality * 3)[1:]
    for start, end, mat in (
        []
        if join == front_join
        else [
            (0, 0.48, upper),
            (0.48, 0.64, mid),
            (0.64, 0.9, base),
            (0.90, 0.94, lip),
            (0.94, 1, carbon),
        ]
    ):
        ts = [t for t in skin_steps() if start <= t <= end]
        if a == aft and start == 0.64:
            # The arch rolls into the opening over dedicated longitudinal
            # edge loops. The inner vanes sit on a shallow inclined plane.
            def cut(t):
                u = clamp((t - 0.711) / 0.189)
                return (-1.145 - 0.355 * u + 0.139 * ramp(0.45, 0, u**0.5), -0.752 + 0.166 * u)

            def arch(t, offset=0.0):
                root = cut(t)[0]
                lift = 0.048 * ramp(0.64, 0.75, t) * ramp(0.90, 0.864, t)
                # Roll the final 35 mm back into the opening.
                lift *= ramp(min(0.39, root - a), 0.05, offset)
                lift -= 0.010 * ramp(0.025, 0, offset) * ramp(0.67, 0.711, t) * ramp(0.90, 0.88, t)
                return side(root - offset, t) + s * X * lift

            ts = [
                0.64,
                0.666,
                0.695,
                0.711,
                0.712,
                0.715,
                0.718,
                0.728,
                0.748,
                0.771,
                0.798,
                0.825,
                0.847,
                0.868,
                0.881,
                0.891,
                0.90,
            ]

            def outside(t):
                offsets = sample(cut(t)[0] - a, 0.055, 8 if game else 16) + [0.032, 0.015, 0.005, 0]
                return [arch(t, d) for d in offsets]

            grid([outside(t) for t in ts], mat, s * X)
            grid([[side(z, t) for z in sample(cut(t)[1], b, 6)] for t in ts], mat, s * X)
            grid(
                [[mix(arch(t), side(cut(t)[1], t), u) for u in sample(0, 1, 5)] for t in ts[:4]],
                mat,
                s * X,
            )

            def inlet(t, u):
                return mix(arch(t), side(cut(t)[1], t), u)

            def throat(t, u):
                v = inlet(t, u)
                return xyz(s * (1.122 - 0.137 * u), v.y, v.z + 0.009)

            for u in [0, 1]:
                grid([[inlet(t, u), throat(t, u)] for t in ts[3:]], lip, Z if u == 0 else -Z)
            for t in [0.711, 0.9]:
                grid([[inlet(t, u), throat(t, u)] for u in sample(0, 1, 8)], lip, Y if t > 0.8 else -Y)
            grid([[throat(t, u) for u in (0, 1)] for t in ts[3:]], black, s * X)
            for j in range(10):
                t = 0.723 + 0.018 * j
                path = [throat(t, u) + s * X * 0.025 for u in [0, 1]]
                strip(path, -s * X * 0.032 + Y * 0.008, carbon)
                strip(path, Y * 0.002, teal if j % 2 == 0 else metal)
        else:
            grid([[side(z, t) for t in ts] for z in zs if z >= rear_join], mat, s * X + Y * 0.38)
    if door:
        for z, n in [(a, -Z), (b, Z)]:
            ts = [0, 0.18, 0.34, 0.48, 0.59, 0.64, 0.72, 0.84, 0.9, 0.94, 1]
            grid([[side(z, t), xyz(s * 0.826, side(z, t).y, z)] for t in ts], lip, n, False)
        grid([[side(z, 1), xyz(s * 0.826, -0.32, z)] for z in zs], carbon, -Y)
        grid([[side(z, 0), xyz(s * 0.826, 0.255, z)] for z in zs], trim, Y)
    else:
        if join != front_join:
            grid([[side(z, 1), xyz(0, -0.35, z)] for z in zs if z >= rear_join], carbon, -Y)
    if b <= aft or a >= fore:
        for j, chunk in enumerate([sample(0, 0.595, 4), sample(0.595, 0.92, 3), sample(0.92, 1.0, 1)]):
            if j == 1 and a > 1.76 and b < 2.24:
                continue
            grid([[deck(z, x * corner(z)) for x in chunk] for z in zs], upper, Y)


def livery(points, mat):
    # Paint ribbons follow the same recessed side panels as the door.
    for a, b, group in [
        (-1.23, d0 - 0.007, "Bodywork"),
        (d0 + 0.007, d1 - 0.007, doorname),
        (d1 + 0.007, 2.0, "Bodywork"),
    ]:
        lo = max(a, points[0][0])
        hi = min(b, points[-1][0])
        if lo >= hi:
            continue
        part(group)
        path = sorted(set(sample(lo, hi, 10 if game else 32) + [z for z, _, _ in points if lo < z < hi]))
        rows = []
        for z in path:
            t1, t2 = [linear(z, [(p[0], p[i]) for p in points]) for i in [1, 2]]
            rows.append([side(z, t) + s * X * 0.004 for t in sample(t1, t2, 2 if game else 3)])
        grid(rows, mat, X * s)


for s, lab in [(-1, "L"), (1, "R")]:
    doorname = "Door." + lab
    part("Bodywork")
    for a, b, n in [
        (rear, aft, 6),
        (aft, d0 - 0.007, 10),
        (d1 + 0.007, fore, 2),
        (fore, 1.77, 6),
        (1.77, 2.22, 6),
        (front_join, front, 4),
    ]:
        body_range(a, b, n)
    for z, dirn in [(d0, Z), (d1, -Z)]:
        grid(
            [
                [side(z, t), xyz(s * 0.772, side(z, t).y, z)]
                for t in [0, 0.18, 0.34, 0.48, 0.59, 0.64, 0.72, 0.84, 0.90, 0.94, 1]
            ],
            black,
            dirn,
            False,
        )
    strip([xyz(s * 0.945, -0.329, d0), xyz(s * 0.945, -0.329, d1)], X * s * -0.163, carbon)
    strip([xyz(s * 0.895, -0.336, -1.18), xyz(s * 0.895, -0.336, 1.47)], X * s * -0.046, jet)

    tube([deck(z, corner(z) * 0.584) + Y * 0.003 for z in sample(1.17, 2.38, 26)], 0.0035, black, 5)
    part("Greenhouse")
    for a, b, m in [
        (aft, -1.36, upper),
        (-1.36, -0.54, glass),
        (-0.54, 0.43, upper),
        (0.43, fore, glass),
    ]:
        zs = sample(a, b, 10 * quality)
        for u, v, col in [
            (0, 0.89, m),
            (0.89, 0.925, gloss if m == glass else upper),
            (0.925, 1.0, upper),
        ]:
            grid(
                [[cabin(z, t) for t in sample(u, v, (6 if game else 16) if u == 0 else 2)] for z in zs],
                col,
                Y,
            )
    # Upholstered headliner, inset from clearcoat.
    grid([[cabin(z, t) - Y * 0.017 for t in sample(0, 1, 7)] for z in sample(-0.54, 0.43, 10)], trim, -Y)
    grid([[cabin(z, t) - Y * 0.013 for t in [0.89, 1]] for z in sample(0.43, fore, 10)], trim, -Y)
    for z in [aft, fore]:
        bezier = [deck(z, t * corner(z)) for t in sample(0, 1, 29)]
        tube(bezier, 0.005, gloss, 8)
        grid([[v, v - Y * 0.034] for v in bezier], lip, -Z if z == aft else Z)
    for z in [-1.36, -0.54, 0.43]:
        tube([cabin(z, t) for t in sample(0, 0.91, 9)], 0.012, gloss)
    for a, b in [(aft, -1.00), (-1.00, d0 - 0.007), (d0 + 0.007, d1 - 0.007), (d1 + 0.007, fore)]:
        isdoor = a > d0 and b < d1
        part(doorname if isdoor else "Greenhouse")
        zs = sample(a, b, 12 * quality)
        for lo, hi, m in [(0, 0.075, black), (0.075, 0.91, glass), (0.91, 1.0, gloss)]:
            if a == aft or b == fore:
                m = upper
            grid(
                [
                    [window(z, t) for t in sample(lo, hi, (3 if m == glass else 1) if game else 12)]
                    for z in zs
                ],
                m,
                X * s,
            )
        tube([window(z, 0.968) for z in zs], 0.009, metal, 8)
        tube([window(z, 0) for z in zs], 0.014, gloss)
        for z in [a, b]:
            tube([window(z, t) for t in sample(0, 1, 6)], 0.020, gloss)
            tube([window(z, t) + s * X * 0.019 for t in sample(0, 1, 6)], 0.004, metal)
        if isdoor:
            tube([window(z, 0.91) + s * X * 0.008 for z in zs], 0.008, black)
            tube([window(z, 0.068) + s * X * 0.006 for z in zs], 0.008, black)
    part(doorname)
    body_range(d0 + 0.007, d1 - 0.007, 14, True)
    # Reflector and recessed latch on door trailing edge.
    box(xyz(s * 0.936, -0.166, d0 + 0.004), (0.116, 0.034, 0.014), warning, 0.009)
    box(xyz(s * 0.937, 0.049, d0 + 0.004), (0.083, 0.084, 0.013), black, 0.016)
    box(xyz(s * 0.937, 0.049, d0 - 0.005), (0.056, 0.029, 0.012), chrome, 0.007)
    box(xyz(s * 0.94, 0.049, d0 - 0.011), (0.048, 0.018, 0.011), black, 0.006)
    # Door pull and gasket integrated above the crease.
    for offset, mat, w, h in [
        (0, black, 0.221, 0.061),
        (0.006, metal, 0.193, 0.04),
        (0.012, upper, 0.178, 0.027),
    ]:
        box(side(-0.236, 0.524) + s * X * (0.008 + offset), (w, h, 0.019), mat, 0.011, s * X, k=2)
    # Tapered stalk and asymmetric D-section mirror pod. The lens sits
    # behind the rim, with a swept painted cap over the black substrate.
    anchor = window(0.793, 0.038)
    foot = xyz(s * 1.064, 0.331, 0.766)
    box(foot, (0.127, 0.043, 0.124), gloss, 0.018)
    grid(
        [
            [
                mix(anchor, foot, u) + xyz(0, dy, dz) * (1 - 0.38 * u)
                for dy, dz in [
                    (-0.015, -0.054),
                    (0.019, -0.021),
                    (0.014, 0.059),
                    (-0.015, 0.064),
                    (-0.015, -0.054),
                ]
            ]
            for u in (0, 1)
        ],
        gloss,
        smooth=False,
    )
    outline = [
        (-0.141, -0.029),
        (-0.122, -0.047),
        (0.068, -0.05),
        (0.124, -0.027),
        (0.147, 0.013),
        (0.135, 0.044),
        (0.109, 0.065),
        (0.064, 0.072),
        (-0.079, 0.044),
        (-0.136, 0.014),
        (-0.141, -0.029),
    ]

    def mirror_loop(z, scale, dx=0, dy=0):
        return [
            xyz(s * (1.117 + dx + x * scale), 0.389 + dy + 0.82 * y * scale, z - 0.20 * x * scale)
            for x, y in outline
        ]

    rim = mirror_loop(0.697, 1)
    glass_edge = mirror_loop(0.703, 0.85)
    grid([glass_edge, rim, mirror_loop(0.742, 1.03)], gloss)
    poly(glass_edge[:-1], chrome, -Z)
    rows = [
        mirror_loop(0.742, 1.03),
        mirror_loop(0.79, 0.93, -0.012),
        mirror_loop(0.852, 0.56, -0.041, -0.004),
        mirror_loop(0.883, 0.18, -0.071, -0.012),
    ]
    grid([row[:5] for row in rows], lip)
    grid([row[4:10] for row in rows], upper)
    grid([row[9:] for row in rows], lip)
    poly(rows[-1][:-1], lip, Z)
    # Finished inner door card.
    box(xyz(s * 0.836, -0.019, 0.298), (1.431, 0.545, 0.074), trim, 0.045, -s * X, k=2)
    box(xyz(s * 0.787, 0.071, 0.298), (1.31, 0.202, 0.048), seat, 0.052, -s * X, k=2)
    box(xyz(s * 0.744, -0.014, 0.223), (0.807, 0.068, 0.137), carbon, 0.029, -s * X, k=2)
    tube(
        [xyz(s * 0.752, 0.018, 0.23), xyz(s * 0.745, 0.097, 0.415), xyz(s * 0.761, 0.109, 0.535)],
        0.018,
        chrome,
    )
    strip([xyz(s * 0.755, 0.173, -0.342), xyz(s * 0.755, 0.173, 0.913)], Y * 0.009, teal)
    ring(xyz(s * 0.79, -0.154, 0.736), -s * X, 0.093, 0, black)
    ring(xyz(s * 0.786, -0.154, 0.736), -s * X, 0.094, 0.085, metal)
    for j in range(-2, 3):
        strip(
            [xyz(s * 0.781, -0.154 + j * 0.023, 0.673), xyz(s * 0.781, -0.154 + j * 0.023, 0.802)],
            Y * 0.008,
            carbon,
        )
    livery(
        [(-0.56, 0.864, 0.865), (-0.22, 0.785, 0.854), (0.18, 0.776, 0.825), (0.91, 0.703, 0.704)], pink
    )
    livery([(-0.42, 0.785, 0.786), (0.24, 0.742, 0.79), (0.91, 0.703, 0.704)], pink)
    livery([(-0.315, 0.882, 0.883), (0.304, 0.838, 0.877), (1.84, 0.717, 0.718)], cyan)
    livery([(0.01, 0.89, 0.891), (0.59, 0.838, 0.874), (1.18, 0.803, 0.804)], cyan)
# Front bumper, pop-ups, rear fascia and four heat-coloured nozzles.
for s, lab in [(-1, "L"), (1, "R")]:
    part("Bodywork")
    for z, n in [(rear, -Z), (front, Z)]:
        # Loft from the actual quarter panel to a recessed fascia. Each station
        # defines a transverse line, with extra depth at the bumper crease.
        nose = z == front
        sections = (
            [
                (0, 0.076, 0.038, 0.815, upper),
                (0.43, 0.068, 0.058, 0.851, upper),
                (0.53, 0.009, 0.084, 0.892, mid),
                (0.60, -0.035, 0.068, 0.907, base),
                (0.66, -0.057, 0.025, 0.901, lip),
                (0.72, -0.078, -0.018, 0.848, carbon),
                (0.84, -0.243, -0.045, 0.789, black),
                (0.89, -0.273, 0.016, 0.81, carbon),
                (0.94, -0.291, 0.064, 0.82, lip),
                (1, -0.331, 0.084, 0.82, carbon),
            ]
            if nose
            else [
                (0, 0.259, 0.008, 0.81, upper),
                (0.29, 0.245, 0.037, 0.920, mid),
                (0.413, 0.207, 0.048, 0.957, mid),
                (0.51, 0.182, 0.014, 0.961, lip),
                (0.65, -0.039, 0.014, 0.965, gloss),
                (0.69, -0.077, 0.068, 1.010, base),
                (0.73, -0.088, 0.136, 1.063, mid),
                (0.76, -0.108, 0.135, 1.063, base),
                (0.80, -0.127, 0.091, 1.034, lip),
                (0.86, -0.163, 0.043, 1.013, carbon),
                (0.94, -0.282, 0.036, 0.980, black),
                (1, -0.327, 0.006, 0.936, carbon),
            ]
        )
        # Sweep from the face to the flank, following the tangent at
        # each end. The top boundary shares the deck edge exactly.
        join = front_join if nose else rear_join
        count = 8 if game else 16
        ends = []
        prev = None
        for i, (t, y, d, w, m) in enumerate(sections):
            line = []
            for u in sample(0, 1, 14 if game else 48):
                p = xyz(s * w * u, y, z + n.z * (d - 0.022 * u**6))
                if i == 0:
                    p = deck(z, corner(z) * u)
                elif nose and 0.6 <= t <= 0.89:
                    p.y += 0.011 * u * u
                elif not nose and 0.65 <= t <= 0.80:
                    p.y += (0.021 if t == 0.65 else 0.052) * ramp(0.21, 0.48, u)
                line.append(p)
            if prev:
                grid([prev, line], m, n)
            prev = line
            ends.append(line[-1])

        # Match the brow, widest point and lower lip to their respective
        # flank loops. Interpolate along chords so the joins stay closed.
        stations = (
            [0, 0.34, 0.64, 0.68, 0.72, 0.78, 0.87, 0.9, 0.94, 1]
            if nose
            else [0, 0.34, 0.48, 0.59, 0.64, 0.68, 0.72, 0.78, 0.84, 0.87, 0.94, 1]
        )
        # Align every face edge with a sampled longitudinal loop.
        loops = skin_steps()
        keys = [(min(loops, key=lambda u: abs(u - t)), p) for t, p in zip(stations, ends)]
        assert len(set(t for t, _ in keys)) == len(keys)

        def wrap(t):
            if t == 0:
                return [side(q, 0) for q in sample(z, join, count)]
            a = linear(t, keys)
            b = side(join, t)
            tangent = (side(join - n.z * 0.01, t) - b).normalized()
            h = a + (s * X - n * 0.12) * abs(b.x - a.x) * 0.72
            k = b - tangent * abs(b.z - a.z) * 0.58
            return [
                a * (1 - u) ** 3 + h * (3 * u * (1 - u) ** 2) + k * (3 * u * u * (1 - u)) + b * u**3
                for u in sample(0, 1, count)
            ]

        # Fair transverse sections without touching either boundary or
        # its first tangent row. Preserve the ridge below the rear lamps.
        net = [wrap(t) for t in loops]
        for iteration in range(7 if game else 20):
            smooth = [row[:] for row in net]
            for i, t in enumerate(loops[1:-1], 1):
                if 0.70 <= t <= 0.74:
                    continue
                for j in range(2, count - 1):
                    a, p, b = (net[k][j] for k in (i - 1, i, i + 1))
                    u = (p - a).length / max((p - a).length + (b - p).length, 1e-6)
                    smooth[i][j] = mix(p, mix(a, b, u), 0.63)
            net = smooth
        for lo, hi, paint in [
            (0, 0.48, upper),
            (0.48, 0.64, mid),
            (0.64, 0.90, base),
            (0.90, 0.94, lip),
            (0.94, 1, carbon),
        ]:
            grid([row for t, row in zip(loops, net) if lo <= t <= hi], paint, n + s * X + Y * 0.3)
        bottom = prev + wrap(1)[1:]
        mesh(
            bottom + [xyz(0, -0.35, join)],
            [(i, i + 1, len(bottom)) for i in range(len(bottom) - 1)],
            carbon,
            False,
            -Y,
        )
    part("Tail")
    # One continuous inset around the two lamp clusters.
    surround = [
        xyz(s * x, y, -2.380 + 0.022 * (x / 0.96) ** 6)
        for x, y in [
            (0, 0.187),
            (0.865, 0.187),
            (0.925, 0.184),
            (0.951, 0.173),
            (0.960, 0.145),
            (0.960, 0.024),
            (0.953, -0.006),
            (0.926, -0.019),
            (0.829, -0.021),
            (0.472, -0.018),
            (0.33, -0.029),
            (0.19, -0.039),
            (0, -0.039),
        ]
    ]
    tube(surround, 0.005, metal, 5)
    for j in range(8):
        y = -0.017 + 0.026 * j
        box(xyz(s * 0.75, y, -2.37), (0.416, 0.005, 0.02), metal, 0.002)
    for x in [0.618, 0.846]:
        p = xyz(s * x, 0.074, -2.382)
        ring(p, -Z, 0.111, 0, gloss, 32)
        ring(p, -Z, 0.111, 0.107, metal, 32, 0.008)
        ring(p - Z * 0.011, -Z, 0.11, 0.058, darkred, 32)
        ring(p - Z * 0.013, -Z, 0.087, 0.071, red, 32)
        ring(p - Z * 0.015, -Z, 0.075, 0.071, hot, 32)
        ring(p - Z * 0.016, -Z, 0.066, 0, darkred, 48)
        ring(p - Z * 0.018, -Z, 0.057, 0.051, gloss, 48)
        ring(p - Z * 0.019, -Z, 0.039, 0.035, metal, 48)
        if not game:
            for t in sample(0, tau, 28)[:-1]:
                ring(p - Z * 0.019 + xyz(0.08 * cos(t), 0.08 * sin(t), 0), -Z, 0.004, 0, hot, 6)
    part("Exhaust")
    # Rolled carbon outlet surrounds continue back into the diffuser.
    rows = []
    for w, h, depth in [
        (0.81, 0.314, -0.043),
        (0.79, 0.299, 0.068),
        (0.749, 0.282, 0.104),
        (0.708, 0.254, 0.098),
        (0.675, 0.236, 0.023),
    ]:
        row = [
            xyz(s * (0.636 + x), -0.196 + y, rear - depth + 0.041 * ramp(0.205, 0.41, x))
            for x, y in capsule(w, h, 0.49 * h, quality * 4)
        ]
        rows.append(row + [row[0]])
    grid(rows[:3], carbon)
    grid(rows[2:4], carbon)
    grid(rows[3:], gloss)
    poly(rows[-1][:-1], black, -Z)
    if not game:
        # Thin polished return around the carbon recess.
        tube(rows[2][:-1], 0.004, metal, 8, True)
        for j in range(8):
            h = -0.28 + j * 0.024
            end = 0.958 - 0.07 * ((h + 0.196) / 0.12) ** 2
            strip([xyz(s * x, h, -2.401) for x in (0.805, end)], Y * 0.004, teal)
    for x in [0.521, 0.753]:
        p = xyz(s * x, -0.194, -2.482)
        for a, b, d, h, mat in [
            (0.109, 0.103, 0.090, 0.002, metal),
            (0.103, 0.099, 0.002, 0, bronze),
            (0.099, 0.093, 0, 0.070, gloss),
            (0.093, 0.080, 0.070, 0.072, gloss),
            (0.080, 0, 0.072, 0.072, black),
        ]:
            ring(p + Z * d, -Z, a, b, mat, 24 * quality, d - h)
        if not game:
            for j in range(6):
                d = 0.015 + j * 0.012
                ring(p + Z * d, -Z, 0.109, 0.109, teal if j in (3, 5) else metal, 64, 0.003)
        for r, d, burnish in [
            (0.108, 0.061, bronze),
            (0.108, 0.045, mid),
            (0.108, 0.028, metal),
            (0.104, 0.003, bronze),
        ]:
            ring(p + Z * d, -Z, r, r + 0.001, burnish, 28 if game else 72, 0.004)
    for x in [0.125]:
        pts = [
            xyz(s * x, y, z)
            for y, z in [(-0.114, -2.492), (-0.347, -2.535), (-0.36, -2.10), (-0.279, -2.05)]
        ]
        grid([[p, p + X * s * 0.044] for p in pts + [pts[0]]], carbon)
        poly(pts, carbon, -X * s)
        poly([p + X * s * 0.044 for p in pts], carbon, X * s)
    box(xyz(s * 0.153, -0.214, -2.411), (0.31, 0.178, 0.09), black, 0.018)
    grid(
        [
            [xyz(s * t, -0.315 - 0.023 * cos(3 * t), z) for t in sample(0, 0.408, 8)]
            for z in [-2.455, -2.334]
        ],
        carbon,
        -Y,
    )
    tube(
        [xyz(s * 0.345, -0.294, -2.458), xyz(s * 0.263, -0.12, -2.442), xyz(0.015 * s, -0.112, -2.438)],
        0.018,
        carbon,
        7,
    )
    for k in range(7):
        y = -0.259 + 0.016 * k
        strip([xyz(s * 0.278, y, -2.423), xyz(s * 0.016, y, -2.423)], Y * 0.005, metal)
    # Carbon pedestals rake back from bolted shoes on the rear deck.
    part("Spoiler.Mounts")
    # Align the foot to the deck slope and keep the bearing at the foil pivot.
    foot = deck(-2.092, 0.439)
    box(foot + Y * 0.008, (0.147, 0.028, 0.296), metal, 0.011, xyz(0, 0.12, 1))
    box(foot + Y * 0.024, (0.121, 0.026, 0.260), gloss, 0.008, xyz(0, 0.12, 1))
    for t in (-1, 1):
        p = foot + X * (0.044 * t) + Y * 0.025
        outline = [
            (0, -0.112),
            (0.05, -0.112),
            (0.237, -0.223),
            (0.266, -0.215),
            (0.266, -0.068),
            (0.226, -0.046),
            (0.051, 0.088),
            (0, 0.105),
        ]
        a = [p + xyz(0, y * 0.93, z) for y, z in outline]
        skin = X * t * 0.015
        poly(a, carbon, -X * t)
        poly([v + skin for v in a], carbon, X * t)
        grid([[v, v + skin] for v in a + [a[0]]], metal, smooth=False)
        for h, z in [(0.032, -0.07), (0.035, 0.054), (0.241, -0.177), (0.24, -0.088)]:
            bolt = p + skin + xyz(0, h * 0.93, z)
            ring(bolt, X * t, 0.016, 0, metal, 10)
            ring(bolt + X * t * 0.003, X * t, 0.008, 0, chrome, 8)
    bearing = pivot["Wing"] + X * s * 0.439
    box(bearing - Y * 0.022, (0.134, 0.087, 0.20), gloss, 0.014)
    box(bearing + Y * 0.006, (0.094, 0.076, 0.089), metal, 0.009)
    for t in (-1, 1):
        ring(bearing + X * t * 0.069, X * t, 0.029, 0, metal, 16)
        ring(bearing + X * t * 0.071, X * t, 0.012, 0, chrome, 8)
    part("Wing")

    # Foil and endplates share the local frame of the moving hinge.
    def wing_point(x, y, z):
        return pivot["Wing"] + xyz(s * x, y, z)

    foil = [
        (0.183, 0.008),
        (0.167, 0.025),
        (0.126, 0.032),
        (0.028, 0.032),
        (-0.108, 0.047),
        (-0.148, 0.055),
        (-0.148, -0.019),
        (-0.085, -0.013),
        (0.02, -0.013),
        (0.115, -0.009),
        (0.169, -0.002),
    ]
    grid([[wing_point(x, y, z) for z, y in foil + [foil[0]]] for x in (0, 0.966)], carbon)
    outline = [
        (-0.085, -0.132),
        (-0.089, -0.109),
        (-0.091, 0.175),
        (-0.082, 0.192),
        (-0.015, 0.222),
        (0.021, 0.227),
        (0.03, 0.213),
        (0.076, -0.171),
        (0.073, -0.185),
        (0.058, -0.188),
    ]
    edges = [
        [wing_point(x, y * scale * 1.08, z * scale * 1.11) for y, z in outline]
        for x, scale in [(0.957, 0.944), (0.962, 1), (0.974, 1), (0.979, 0.944)]
    ]
    poly(edges[0], carbon, -X * s)
    poly(edges[-1], carbon, X * s)
    grid([row + [row[0]] for row in edges], metal)
    for y, z in [(0.011, 0.118), (0.033, -0.113)]:
        p = wing_point(0.98, y, z)
        ring(p, X * s, 0.011, 0, metal, 10)
        ring(p + X * s * 0.002, X * s, 0.005, 0, chrome, 8)
    exec((root / "art" / "nose.py").read_text())
part("Tail")

box(xyz(0, 0.066, -2.373), (1.11, 0.048, 0.014), darkred, 0.021)
box(xyz(0, 0.066, -2.383), (1.11, 0.021, 0.006), red, 0.009)
box(xyz(0, 0.066, -2.387), (1.101, 0.007, 0.005), hot)
# Cockpit
part("Cabin")
box(xyz(0, -0.308, -0.052), (1.70, 0.041, 2.477), carbon)
box(xyz(0, -0.028, -0.708), (1.78, 0.57, 0.082), trim)
box(xyz(0, 0.199, -1.147), (1.688, 0.121, 0.913), seat, 0.045)
box(xyz(0, -0.045, 1.06), (1.75, 0.562, 0.082), black)
for s in [-1, 1]:
    box(xyz(s * 0.876, -0.021, -1.043), (0.123, 0.589, 0.912), trim, 0.031)
    box(xyz(s * 0.876, -0.028, 1.166), (0.11, 0.581, 0.256), trim, 0.032)
    box(xyz(s * 0.854, -0.276, 0.238), (0.183, 0.09, 1.93), metal, 0.031)
    part("Seats")
    cx = s * 0.43
    box(xyz(cx, -0.205, -0.006), (0.578, 0.136, 0.658), trim, 0.067, k=4)
    box(xyz(cx, -0.123, -0.016), (0.408, 0.059, 0.596), seat, 0.029, k=3)
    box(xyz(cx, 0.12, -0.359), (0.537, 0.731, 0.119), trim, 0.107, xyz(0, 0.226, 1), k=3)
    box(xyz(cx, 0.138, -0.287), (0.381, 0.632, 0.069), seat, 0.078, xyz(0, 0.226, 1), k=3)
    box(xyz(cx, 0.465, -0.445), (0.339, 0.207, 0.153), trim, 0.075, k=4)
    for i in [-1, 1]:
        x = cx + i * 0.244
        ellipsoid(xyz(x, -0.104, 0.012), (0.071, 0.086, 0.302), accent, 10, 5)
        tube([xyz(x, 0.358, -0.294), xyz(x, 0.157, -0.216), xyz(x, -0.102, -0.171)], 0.058, accent, 9)
        tube([xyz(x, 0.341, -0.233), xyz(x, 0.159, -0.156), xyz(x, -0.093, -0.107)], 0.005, cyan, 5)
        box(xyz(cx + i * 0.101, 0.353, -0.281), (0.142, 0.056, 0.04), black, 0.016)
        box(xyz(cx + i * 0.101, 0.353, -0.254), (0.108, 0.03, 0.02), metal, 0.014)
    # Raised piping, stitched bolsters and shoulder harness loops.
    for a in [-1, 1]:
        box(xyz(cx + 0.213 * a, 0.227, -0.297), (0.04, 0.354, 0.032), carbon, 0.012, xyz(0, 0.226, 1))
        tube([xyz(cx + 0.181 * a, -0.086, z) for z in [-0.191, 0.219, 0.254]], 0.005, cyan, 5)
        tube(
            [
                xyz(cx + 0.165 * a, 0.446, -0.38),
                xyz(cx + 0.165 * a, 0.567, -0.364),
                xyz(cx + 0.15 * a, 0.593, -0.354),
            ],
            0.005,
            accent,
            5,
        )
        stitching([xyz(cx + 0.167 * a, -0.093, z) for z in sample(-0.159, 0.224, 24)])
        stitching([xyz(cx + 0.173 * a, h, -0.247 - 0.225 * h) for h in sample(-0.062, 0.29, 23)])
    box(xyz(cx - s * 0.322, -0.074, -0.113), (0.042, 0.124, 0.074), black, 0.016)
    box(xyz(cx - s * 0.322, -0.011, -0.119), (0.032, 0.008, 0.047), warning)
    for j in range(4):
        z = -0.14 + j * 0.113
        box(xyz(cx, -0.088, z), (0.382, 0.008, 0.008), trim)
    part("Cabin")
# Shape, skin and equip the cabin before rigid assembly.
exec((root / "art" / "cockpit.py").read_text())

if not game:
    # Parked readout in the master only. The runtime drives the same
    # seven-segment folds from live telemetry.
    part("Display")
    for slot in [-1, 0, 1]:
        x = -0.43 + slot * 0.052
        for yo in [-0.031, 0.031]:
            box(xyz(x, 0.384 + yo, 0.534), (0.027, 0.005, 0.003), teal, 0.001)
        for xo in [-0.016, 0.016]:
            for yo in [-0.015, 0.015]:
                box(xyz(x + xo, 0.384 + yo, 0.534), (0.005, 0.024, 0.003), teal, 0.001)
    for slot in range(12):
        box(
            xyz(-0.511 + 0.015 * slot, 0.339, 0.534),
            (0.011, 0.004, 0.003),
            warning if slot > 8 else teal,
        )
    # Instrument legend and embroidered headrest badges.
    for content, p, h, axis, style in [
        ("km/h", xyz(-0.43, 0.433, 0.532), 0.014, -Z, white),
        ("06", xyz(-0.43, 0.465, -0.366), 0.055, Z, cyan),
        ("06", xyz(0.43, 0.465, -0.366), 0.055, Z, cyan),
    ]:
        curve = bpy.data.curves.new("Lettering", "FONT")
        curve.body = content
        curve.align_x = "CENTER"
        curve.align_y = "CENTER"
        curve.size = h
        curve.extrude = 0.00035
        curve.materials.append(style)
        lettering = bpy.data.objects.new("Mark." + content, curve)
        scene.collection.objects.link(lettering)
        lettering.location = to_bl(p)
        lettering.rotation_euler = V(to_bl(axis)).to_track_quat("Z", "Y").to_euler()


# Apply the bumper rake across every matching station, including the
# marker lights, grille and lower splitter. The headlamp pivots stay fixed.
def rake(p):
    x, y, z = p
    if z > 2.06:
        inset = linear(y, [(-0.34, 0.154), (-0.28, 0.167), (-0.235, 0.144), (-0.04, 0.034), (0.01, 0.0)])
        z -= inset * ramp(2.06, 2.415, z)
        y += 0.033 * ramp(2.22, 2.40, z + inset) * ramp(-0.02, -0.29, y)
    if z < -1.67 and y < 0.39:
        # Broaden the lamp panel and carry its mass down to the valance.
        x *= (
            1.0
            + 0.045 * ramp(-1.67, -2.32, z) * ramp(0.55, 0.33, y)
            + 0.021 * ramp(-1.77, -2.32, z) * ramp(-0.24, 0.0, y) * ramp(0.39, 0.12, y)
        )
        y -= 0.021 * ramp(-1.67, -2.32, z) * ramp(-0.045, -0.25, y)
        z += (0.035 * ramp(-0.08, -0.36, y) + 0.019 * ramp(0.12, 0.32, y)) * ramp(-2.0, -2.35, z)
    return xyz(x, y, z)


# Assemble meshes. Hinge rotations are authored in pivot-local coordinates.
objects = []
for name, (vertices, faces, materials, smooth) in parts.items():
    center = pivot.get(name, V())
    data = bpy.data.meshes.new(name)
    data.from_pydata(
        [to_bl((v if name.startswith("Lamp.") else rake(v)) - center) for v in vertices], [], faces
    )
    data.update()
    indices = {}
    for face, m, sm in zip(data.polygons, materials, smooth):
        if m not in indices:
            indices[m] = len(indices)
            data.materials.append(m)
        face.material_index = indices[m]
        face.use_smooth = sm
    data.validate(verbose=False)
    # Separate clearcoat strips and livery panels still need a continuous highlight.
    from collections import defaultdict

    near = defaultdict(list)
    for v in data.vertices:
        near[tuple(round(u, 5) for u in v.co)].append(v.index)
    normals = [v.normal.copy() for v in data.vertices]
    for family in near.values():
        if len(family) > 1:
            original = [normals[j] for j in family]
            for i in family:
                normals[i] = sum(
                    (normal for normal in original if normal.dot(normals[i]) > 0.77), V()
                ).normalized()
    data.normals_split_custom_set(
        [
            normals[loop.vertex_index] if polygon.use_smooth else polygon.normal
            for polygon in data.polygons
            for loop in data.loops[polygon.loop_start : polygon.loop_start + polygon.loop_total]
        ]
    )
    data.update()
    ob = bpy.data.objects.new(name, data)
    scene.collection.objects.link(ob)
    objects.append(ob)
    ob.location = to_bl(center)
    ob.select_set(True)
    if name in poses:
        axis, deg = poses[name]
        ob.rotation_mode = "QUATERNION"
        for frame, f in [(1, 0), (31, 1), (75, 1), (113, 0), (121, 0)]:
            if name == "Steering" and frame == 75:
                f = -1
            ob.rotation_quaternion = Quaternion(to_bl(axis), radians(deg * f))
            ob.keyframe_insert(data_path="rotation_quaternion", frame=frame)
scene.frame_set(1)
bpy.context.view_layer.objects.active = objects[0]
for o in objects:
    print(o.name, o.location[:], o.dimensions[:], len(o.data.vertices))
print("Triangle count", sum(len(o.data.loop_triangles) for o in objects))
if "maps" in args:
    exec((root / "art" / "maps.py").read_text())
if game:
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.quads_convert_to_tris(quad_method="BEAUTY", ngon_method="BEAUTY")
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.ops.export_scene.gltf(
        filepath=str(root / "assets" / "fastback.glb" if "maps" in args else out / "preview.glb"),
        export_format="GLB",
        use_selection=True,
        export_animation_mode="SCENE",
        export_tangents="maps" in args,
        export_image_format="AUTO",
        export_force_sampling=True,
        export_yup=True,
    )
    if "maps" in args:
        exec((root / "art" / "tangents.py").read_text())
        complete_tangents(root / "assets" / "fastback.glb")
    add_headlights = runpy.run_path(str(root / "art" / "headlights.py"))["add_headlights"]
    add_headlights(root / "assets" / "fastback.glb" if "maps" in args else out / "preview.glb")
# Product studio. All off-mesh objects are excluded from the game build.
scene.render.engine = "CYCLES"
scene.cycles.samples = 10 if "quick" in args else 32
scene.cycles.use_denoising = True
try:
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"
    prefs.get_devices()
    for device in prefs.devices:
        device.use = device.type == "OPTIX"
    if any(d.use for d in prefs.devices):
        scene.cycles.device = "GPU"
except Exception as e:
    print("CPU fallback", e)
scene.render.resolution_x = 960 if "quick" in args else 1600
scene.render.resolution_y = 580 if "quick" in args else 920
scene.render.resolution_percentage = 100
scene.world = bpy.data.worlds.new("Grey cove")
scene.world.color = (0.18, 0.19, 0.22)
scene.view_settings.view_transform = "AgX"
scene.view_settings.look = "AgX - Medium High Contrast"


def orient(obj, target):
    obj.rotation_euler = (V(to_bl(target)) - obj.location).to_track_quat("-Z", "Y").to_euler()


def light(p, target, power, w, h, c):
    bpy.ops.object.light_add(type="AREA", location=to_bl(p))
    o = bpy.context.object
    o.data.shape = "RECTANGLE"
    o.data.size = w
    o.data.size_y = h
    o.data.energy = power
    o.data.color = c
    orient(o, target)
    return o


bpy.ops.mesh.primitive_plane_add(size=180, location=(0, 0, -0.565))
floor = bpy.context.object
floor.data.materials.append(material("Studio.Ground", "555867", 0.31, 0.35))
light(xyz(2.1, 4.0, -0.65), V(), 670, 6.0, 1.4, (0.86, 0.9, 1.0))
light(xyz(-3.0, 3.6, -0.55), V(), 700, 7.0, 0.47, (0.62, 0.78, 1.0))
light(xyz(-0.6, 3.9, 4.5), V(), 680, 3.2, 0.6, (1.0, 0.82, 0.79))
light(xyz(0.5, 2.1, -4.4), V(), 455, 4.0, 0.5, (1.0, 0.76, 0.86))
light(xyz(3.4, 0.4, 0.69), V(), 115, 1.0, 3.0, (0.49, 0.63, 1.0))
light(xyz(0, -0.43, 0), xyz(0, -1.0, 0), 16, 1.3, 2.9, (0.02, 0.8, 1.0))
bpy.ops.object.camera_add()
cam = bpy.context.object
scene.camera = cam
cam.data.clip_start = 0.015


def view(name, p, target, lens, frame=1):
    scene.frame_set(frame)
    cam.location = to_bl(p)
    cam.data.lens = lens
    orient(cam, target)
    scene.render.filepath = str(out / (("game-" if game else "master-") + name + ".png"))


view("rear", xyz(-5.05, 1.89, -6.55), xyz(0, 0.12, 0), 51)
if not game and ("maps" in args or "master" in args):
    bpy.ops.object.select_all(action="DESELECT")
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            area.spaces.active.region_3d.view_perspective = "CAMERA"
            area.spaces.active.overlay.show_overlays = False
            area.spaces.active.shading.color_type = "MATERIAL"
    bpy.ops.file.pack_all()
    bpy.ops.wm.save_as_mainfile(filepath=str(root / "art" / "Fastback.blend"))
if "show" in args:
    bpy.ops.render.render(write_still=True)
    for a in [
        ("front", xyz(5.0, 1.27, 6.4), xyz(0, 0.15, 0), 48, 42),
        ("doors", xyz(-5.0, 3.0, -4.9), xyz(0, 0.16, 0), 41, 42),
        ("side", xyz(-9.8, 0.8, 0), xyz(0, 0.18, 0), 58),
        ("cockpit", xyz(-0.43, 0.605, -0.16), xyz(-0.31, 0.375, 0.62), 18, 1),
        ("low", xyz(2.66, 0.06, 5.5), xyz(0, 0.13, 0), 43, 40),
    ]:
        view(*a)
        bpy.ops.render.render(write_still=True)
