"""Build the four Driftroads selection blockouts. Coordinates are glTF X,Y,Z."""

from pathlib import Path
from math import copysign, sin, cos, pi, hypot
import runpy
import bpy
import bmesh

add_headlights = runpy.run_path(str(Path(__file__).with_name("headlights.py")))["add_headlights"]
out = Path(__file__).resolve().parents[1] / "assets" / "placeholders"


def material(name, rgb, metal=0.25, rough=0.29, light=0):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*rgb, 1)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (*rgb, 1)
    shader.inputs["Metallic"].default_value = metal
    shader.inputs["Roughness"].default_value = rough
    if light:
        shader.inputs["Emission Color"].default_value = (*rgb, 1)
        shader.inputs["Emission Strength"].default_value = light
    return mat


def xyz(p):
    x, y, z = p
    return (x, -z, y)


def mesh(name, verts, faces, mat, bevel=0, smooth=False, parent=None):
    data = bpy.data.meshes.new(name)
    data.from_pydata([xyz(v) for v in verts], [], faces)
    bm = bmesh.new()
    bm.from_mesh(data)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    if bevel:
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=bevel, segments=3, clamp_overlap=True)
    if smooth or bevel:
        for face in bm.faces:
            face.smooth = True
        for edge in bm.edges:
            edge.smooth = edge.calc_face_angle(0.0) < 0.81
    bm.to_mesh(data)
    bm.free()
    data.materials.append(mat)
    obj = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(obj)
    if parent:
        obj.parent = parent
        obj.location = -parent.location
    return obj


def loft(name, rows, mat, bevel=0, smooth=False, parent=None, caps=True):
    n = len(rows[0])
    faces = []
    for k in range(0, n * (len(rows) - 1), n):
        for j in range(n):
            a, b = k + j, k + (j + 1) % n
            faces.append((a, b, b + n, a + n))
    if caps:
        faces += [tuple(reversed(range(n))), tuple(range(len(rows) * n - n, len(rows) * n))]
    return mesh(name, sum(rows, []), faces, mat, bevel, smooth, parent)


def box(name, x, y, z, w, h, d, mat, r=0.008, parent=None):
    loft(
        name,
        [
            [
                (x + i * w / 2, y + j * h / 2, z + k * d / 2)
                for i, j in [(-1, -1), (1, -1), (1, 1), (-1, 1)]
            ]
            for k in [-1, 1]
        ],
        mat,
        min(r, w / 4, h / 4, d / 4),
        parent=parent,
    )


def interpolate(stations, subdivisions):
    # Cubic Hermite interpolation between body sections.
    for i, (a, b) in enumerate(zip(stations, stations[1:])):
        p, q = stations[max(i - 1, 0)], stations[min(i + 2, len(stations) - 1)]
        for j in range(subdivisions):
            t = j / subdivisions
            yield [
                x + (y - x) * t * t * (3 - 2 * t) + t * (1 - t) * ((1 - t) * (y - u) - t * (v - x)) * 0.5
                for u, x, y, v in zip(p, a, b, q)
            ]
    yield stations[-1]


def panel(name, sections, mat, radius=0.01, smooth=False, parent=None):
    # Each row defines a trapezoid across the car, with optional lateral offset.
    rows = []
    for z, lo, hi, a, b, *shift in sections:
        x = shift[0] if shift else 0.0
        rows.append([(x - lo, a, z), (x + lo, a, z), (x + hi, b, z), (x - hi, b, z)])
    loft(name, rows, mat, radius, smooth, parent)


def oval(x, y, z, w, h, power):
    def rounded(t):
        return copysign(abs(t) ** power, t)

    return [(x + w * rounded(cos(i * pi / 20)), y + h * rounded(sin(i * pi / 20)), z) for i in range(40)]


def rim(name, x, y, z, w, h, t, depth, mat, power=0.48):
    loft(
        name,
        [
            oval(x, y, z + depth, w, h, power),
            oval(x, y, z, w, h, power),
            oval(x, y, z - 0.005, w - t, h - t, power),
            oval(x, y, z + depth, w - t, h - t, power),
        ],
        mat,
        smooth=True,
        caps=False,
    )


def thruster(x, y, w, h, power):
    rim("Nozzle", x, y, -2.47, w, h, 0.024, 0.155, metal, power)
    rim("Insulator", x, y, -2.455, w - 0.022, h - 0.022, 0.015, 0.09, black, power)
    loft("Jet core", [oval(x, y, z, w - 0.036, h - 0.036, power) for z in [-2.42, -2.40]], jet)
    for dy in [-0.32, 0, 0.32]:
        box("Vane", x, y + dy * h, -2.43, w * 1.45, 0.011, 0.04, dark)


# Body stations: longitudinal position, half breadth, top edge.
# Canopy: rear base, rear roof edge, front roof edge, front base, roof height.
cars = [
    (
        "08-longbow",
        (0.79, 0.046, 0.012),
        [
            (-2.33, 1.09, 0.32),
            (-1.98, 1.19, 0.34),
            (-1.45, 1.22, 0.35),
            (-0.4, 1.1, 0.29),
            (0.52, 1.07, 0.26),
            (1.55, 1.1, 0.22),
            (2.18, 1.01, 0.12),
            (2.52, 0.90, 0.065),
        ],
        (-1.96, -1.37, -0.44, 0.56, 0.82),
    ),
    (
        "10-crossfire",
        (1, 0.58, 0.005),
        [
            (-2.32, 1.18, 0.36),
            (-1.53, 1.23, 0.37),
            (-0.62, 1.18, 0.34),
            (0.03, 1.09, 0.29),
            (1.25, 1.07, 0.22),
            (1.92, 1.07, 0.105),
            (2.36, 1.0, 0.002),
        ],
        (-1.76, -0.53, 0.25, 1.43, 0.84),
    ),
    (
        "11-revenant",
        (0.285, 0.012, 0.109),
        [
            (-2.33, 1.055, 0.26),
            (-2.1, 1.19, 0.306),
            (-1.66, 1.25, 0.34),
            (-1.3, 1.23, 0.33),
            (-0.47, 1.1, 0.26),
            (0.38, 1.06, 0.209),
            (1.26, 1.14, 0.164),
            (1.88, 1.095, 0.074),
            (2.27, 0.98, -0.042),
            (2.46, 0.87, -0.105),
        ],
        (-2.03, -0.73, -0.07, 1.19, 0.695),
    ),
    (
        "12-sundowner",
        (0.03, 0.204, 0.55),
        [
            (-2.335, 1.0, 0.25),
            (-2.1, 1.135, 0.306),
            (-1.65, 1.19, 0.33),
            (-1.12, 1.15, 0.32),
            (-0.49, 1.07, 0.22),
            (0.41, 1.06, 0.215),
            (1.23, 1.135, 0.247),
            (1.83, 1.08, 0.153),
            (2.16, 1.0, 0.026),
            (2.31, 0.944, -0.04),
        ],
        (-1.4, -0.72, 0.17, 1.32, 0.795),
    ),
]
for idx, (key, rgb, stations, cabin) in enumerate(cars):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    paint = material("Body colour", rgb, 0.56, 0.21)
    black = material("Carbon", (0.009, 0.013, 0.022), 0.36, 0.31)
    dark = material("Vent", (0.003, 0.004, 0.007), 0.15, 0.65)
    tint = material("Smoked canopy", (0.006, 0.016, 0.03), 0.61, 0.105)
    metal = material("Titanium", (0.39, 0.32, 0.31), 0.87, 0.22)
    line = material("Pinstripe", (0.95, 0.59, 0.27), 0.62, 0.17)
    cyan = material("Sill", (0.002, 0.55, 0.9), light=1.4)
    lamp = material("Headlight", (1, 0.89, 0.67), light=4)
    amber = material("Indicator", (1, 0.195, 0.013), light=1.7)
    red = material("Tail", (1, 0.002, 0.024), light=4)
    jet = material("Jet", (0.12, 0.76, 0.94), light=1)
    curved = idx >= 2
    sections = list(interpolate(stations, 5 if curved else 2))

    def body_ring(w, h, z):
        half = [
            (0, -0.321),
            (0.84 * w, -0.306),
            (0.957 * w, -0.235),
            (0.997 * w, h - 0.165),
            (w, h - 0.102),
            (0.971 * w, h - 0.032),
            (0.84 * w, h),
            (0, h + 0.015),
        ]
        if not curved:
            half = [
                (0, -0.321),
                (0.85 * w, -0.318),
                (0.993 * w, h - 0.155),
                (w, h - 0.105),
                (0.923 * w, h - 0.013),
                (0.8 * w, h),
                (0, h + 0.014),
            ]
        return [(x, y, z) for x, y in half + [(-x, y) for x, y in half[-2:0:-1]]]

    loft("Monocoque", [body_ring(w, h, z) for z, w, h in sections], paint, smooth=True)
    panel("Floor", [(z, w * 0.87, w * 0.917, -0.349, -0.264) for z, w, h in stations], black)
    for side in [-1, 1]:

        def edge(name, scale, depth, thick, mat):
            loft(
                name,
                [
                    [
                        (side * (w * scale + a), h + depth + b, z)
                        for a, b in [(0, 0), (0.008, 0), (0.008, thick), (0, thick)]
                    ]
                    for z, w, h in sections
                ],
                mat,
            )

        if idx == 0:
            edge("Coachline", 0.998, -0.142, 0.017, line)
        if idx == 1:
            edge("Belt", 0.999, -0.15, 0.012, black)
        for dy, mat in [(-0.31, metal if idx == 3 else black), (-0.342, cyan)]:
            loft(
                "Sill",
                [
                    [
                        (side * (0.91 * w + a), dy + b, z)
                        for a, b in [(-0.045, 0), (0.015, 0), (0.015, 0.017), (-0.045, 0.017)]
                    ]
                    for z, w, h in sections
                ],
                mat,
            )
    a, b, c, d, h = cabin
    # Wraparound glass with independent roof and buttresses.
    panel(
        "Greenhouse",
        [
            (a, 0.875, 0.86, 0.115, 0.29),
            (b - 0.22, 0.893, 0.759, 0.125, h - 0.098),
            (b, 0.895, 0.719, 0.12, h),
            (c, 0.863, 0.706, 0.108, h - 0.012),
            (c + 0.16, 0.86, 0.742, 0.104, h - 0.055),
            (d, 0.88, 0.861, 0.066, 0.206),
        ],
        tint,
        0.028,
        True,
    )
    panel(
        "Roof",
        [
            (b - 0.12, 0.738, 0.72, h - 0.08, h - 0.019),
            (b + 0.08, 0.732, 0.705, h - 0.033, h + 0.035),
            (c - 0.12, 0.73, 0.701, h - 0.035, h + 0.028),
            (c + 0.095, 0.735, 0.703, h - 0.067, h - 0.011),
        ],
        tint if idx == 3 else paint,
        0.017,
        True,
    )
    for s in [-1, 1]:
        panel(
            "Sail",
            [
                (a, 0.061, 0.075, 0.243, 0.32, s * 0.862),
                (b - 0.08, 0.08, 0.076, 0.268, h - 0.009, s * 0.775),
                (b + 0.075, 0.063, 0.038, 0.251, h + 0.003, s * 0.759),
            ],
            paint if idx in (1, 3) else black,
            0.012,
        )
        box("Stem", s * 0.943, 0.337, d - 0.356, 0.234, 0.031, 0.046, black)
        box("Mirror", s * 1.058, 0.374, d - 0.315, 0.197, 0.108, 0.176, paint, 0.041)
        box("Mirror glass", s * 1.058, 0.374, d - 0.405, 0.154, 0.073, 0.012, tint)
    # Vent faces, arranged along the actual shoulder rather than a single flat plane.
    start, end = [(-1.19, -0.48), (-1.95, -0.56), (-1.72, -0.69), (-1.05, -0.62)][idx]

    def surface(z):
        for (z0, w0, h0), (z1, w1, h1) in zip(sections, sections[1:]):
            if z0 <= z <= z1:
                u = (z - z0) / (z1 - z0)
                return w0 + u * (w1 - w0), h0 + u * (h1 - h0)
        raise ValueError(z)

    def flank(z, y):
        w, top = surface(z)
        ring = body_ring(w, top, z)
        for (x0, y0, _), (x1, y1, _) in zip(ring, ring[1:]):
            if y0 <= y <= y1 and y1 > y0:
                return x0 + (x1 - x0) * (y - y0) / (y1 - y0)
        return w

    for s in [-1, 1]:

        def vent(u, v, bias):
            shift = [0.218, 0.31, 0.36, -0.156][idx]
            z = start + u * (end - start) + shift * (v - 0.5)
            w, top = surface(z)
            y = -0.259 + v * (top + 0.07)
            return (s * (flank(z, y) + bias), y, z)

        for i in range(6):
            strip = [[vent(k / 6, j / 10, 0.013) for j in range(11)] for k in [i, i + 1]]
            mesh("Side intake", sum(strip, []), [(j, j + 1, j + 12, j + 11) for j in range(10)], dark)
            for j in range(5):
                h0 = 0.054 + 0.19 * j
                mesh(
                    "Strake",
                    [
                        vent(k / 6, v, 0.025 if v == h0 else 0.044)
                        for k in [i, i + 1]
                        for v in (h0, h0 + 0.045)
                    ],
                    [(0, 1, 3, 2)],
                    black,
                )
                if i == 4 and j < 4:
                    mesh(
                        "Bleed",
                        [vent(k / 6, v, 0.037) for k in [i, i + 1] for v in (h0 + 0.05, h0 + 0.064)],
                        [(0, 1, 3, 2)],
                        cyan,
                    )
            if idx == 2:
                mesh(
                    "Brow",
                    [vent(k / 6, v, 0.028) for k in [i, i + 1] for v in (1.0, 1.035)],
                    [(0, 1, 3, 2)],
                    line,
                )
        # A door shut line and inset release follow each flank.
        handle_z = end + 0.36
        _, shoulder = surface(handle_z)
        box(
            "Release",
            s * (flank(handle_z, shoulder - 0.105) + 0.006),
            shoulder - 0.105,
            handle_z,
            0.017,
            0.036,
            0.19,
            black,
        )
        for seam_z, lean in [(end + 0.22, 0.112), (d - 0.1, -0.036)]:

            def seam(j, delta):
                v = j / 10
                z = seam_z + lean * (v - 0.5) + delta
                y = -0.243 + v * (surface(z)[1] + 0.20)
                return (s * (flank(z, y) + 0.006), y, z)

            mesh(
                "Door seam",
                [seam(j, delta) for delta in (0, 0.009) for j in range(11)],
                [(j, j + 1, j + 12, j + 11) for j in range(10)],
                black,
            )
        if idx == 1:
            for i in range(19):
                for j in range(3):
                    z = -0.372 + i * 0.094 + j * 0.054
                    w, _ = surface(z)
                    box(
                        "Check",
                        s * (flank(z, -0.236 + j * 0.049) + 0.003),
                        -0.236 + j * 0.049,
                        z,
                        0.014,
                        0.05,
                        0.048,
                        black,
                        0,
                    )
    if idx in (0, 1, 2):
        for j in range(8):
            f = (j + 0.3) / 8
            y = 0.312 + f * (h - 0.296)
            z = a + (b - a) * f
            box("Rear shade", 0, y, z, 1.56 - 0.21 * f, 0.03, (b - a) * 0.15, black)
    if idx in (1, 3):
        for j in range(7):
            box(
                "Deck vane", 0, 0.394 if idx == 1 else 0.35, -2.17 + 0.111 * j, 1.42, 0.025, 0.084, black
            )
    z, w, h = stations[-1]
    box("Chin", 0, -0.253, z - 0.064, w * 1.98, 0.09, 0.222, black, 0.019)
    box("Mouth", 0, -0.144, z, w * 1.804, 0.171, 0.062, dark)
    for i in range(3):
        box("Grille", 0, -0.194 + 0.044 * i, z + 0.035, 1.03, 0.014, 0.015, black)
    for s in [-1, 1]:
        box("Marker", s * 0.685, -0.145, z + 0.045, 0.24, 0.032, 0.035, amber)
        if idx in (1, 3):
            # Parent origin at the rear hinge. The renderer rotates by -28 degrees.
            hinge = bpy.data.objects.new("Lamp.L" if s < 0 else "Lamp.R", None)
            bpy.context.scene.collection.objects.link(hinge)
            hinge.location = xyz((s * 0.663, 0.211, 1.48))
            panel(
                "Lamp hood",
                [
                    (1.46, 0.19, 0.18, 0.158, 0.221, s * 0.663),
                    (1.92, 0.176, 0.181, -0.065, 0.14, s * 0.663),
                ],
                paint,
                0.014,
                parent=hinge,
            )
            box("Hood trim", s * 0.663, 0.031, 1.924, 0.342, 0.19, 0.036, black, 0.01, hinge)
            box("Beam", s * 0.663, 0.033, 1.943, 0.28, 0.122, 0.022, lamp, 0.01, hinge)
        elif idx == 0:
            box("Lightwell", s * 0.641, 0.016, z + 0.017, 0.52, 0.108, 0.036, black)
            for j in [-1, 1]:
                box("Beam", s * 0.641 + j * 0.117, 0.017, z + 0.043, 0.205, 0.051, 0.022, lamp)
            for j in range(6):
                box(
                    "Bonnet slot",
                    s * 0.52,
                    0.261 - 0.004 * j,
                    0.83 + j * 0.072,
                    0.319,
                    0.017,
                    0.048,
                    dark,
                )
        else:
            box("Projector well", s * 0.696, 0.084, 1.955, 0.42, 0.065, 0.22, black)
            for j in [-1, 1]:
                box("Beam", s * 0.696 + j * 0.088, 0.099, 2.061, 0.145, 0.053, 0.046, lamp)
    # Rear masks and light signatures.
    box("Diffuser", 0, -0.205, -2.316, 2.02, 0.298, 0.19, black, 0.054)
    for i in range(-4, 5):
        box("Fin", i * 0.192, -0.288, -2.282, 0.027, 0.19, 0.309, dark)
    box("Tail mask", 0, 0.115, -2.336, 2.053, 0.299, 0.089, dark, 0.04)
    for j in range(4):
        box("Louvre", 0, 0.029 + 0.061 * j, -2.381, 2.008, 0.017, 0.014, black)
    for s in [-1, 1]:
        if idx == 0:
            for j in range(3):
                x = s * (0.57 + j * 0.153)
                loft(
                    "Blade",
                    [
                        [
                            (x + s * y * 0.49 + dx, y + 0.109, -2.4 + dz)
                            for dx, dz in [(-0.036, 0), (0.036, 0), (0.036, 0.021), (-0.036, 0.021)]
                        ]
                        for y in [-0.112, 0.112]
                    ],
                    red,
                    0.007,
                )
            thruster(s * 0.584, -0.199, 0.395, 0.145, 0.45)
        elif idx == 1:
            for j in range(3):
                x = s * (0.541 + j * 0.179)
                box("Socket", x, 0.118, -2.389, 0.159, 0.168, 0.033, metal)
                box("Lamp", x, 0.118, -2.413, 0.121, 0.12, 0.032, red)
            thruster(s * 0.775, -0.189, 0.197, 0.197, 1.0)
            panel(
                "Wing support",
                [
                    (-2.35, 0.074, 0.046, 0.271, 0.782, s * 1.112),
                    (-2.11, 0.069, 0.05, 0.272, 0.779, s * 1.112),
                    (-1.763, 0.053, 0.04, 0.309, 0.398, s * 1.112),
                ],
                paint,
                0.01,
            )
        elif idx == 2:
            rim("Neon loop", s * 0.541, 0.124, -2.402, 0.394, 0.091, 0.023, 0.016, red, 0.55)
            for x in [0.105, 0.313]:
                thruster(s * x, -0.192, 0.101, 0.101, 1.0)
        else:
            thruster(s * 0.645, -0.19, 0.268, 0.127, 0.65)
    if idx == 0:
        panel(
            "Kamm lip",
            [(-2.367, 1.067, 1.035, 0.27, 0.439), (-2.04, 1.092, 1.09, 0.3, 0.343)],
            paint,
            0.018,
        )
    elif idx == 1:
        box("Aerofoil", 0, 0.751, -2.219, 2.246, 0.078, 0.299, black, 0.024)
    elif idx == 2:
        panel(
            "Ducktail",
            [(-2.373, 1.0, 0.972, 0.225, 0.346), (-2.082, 1.071, 1.042, 0.262, 0.321)],
            paint,
            0.019,
            True,
        )
    else:
        hoop = [
            (-1.086, 0.245),
            (-1.009, 0.453),
            (-0.926, 0.551),
            (-0.782, 0.596),
            (0, 0.615),
            (0.782, 0.596),
            (0.926, 0.551),
            (1.009, 0.453),
            (1.086, 0.245),
        ]
        path = list(interpolate(hoop, 4))
        rails = []
        for i, (x, y) in enumerate(path):
            ax, ay = path[max(i - 1, 0)]
            bx, by = path[min(i + 1, len(path) - 1)]
            length = hypot(bx - ax, by - ay)
            nx, ny = (ay - by) / length, (bx - ax) / length
            rails.append(
                [
                    (x + nx * e, y + ny * e, -2.16 + dz)
                    for e, dz in [(-0.036, -0.086), (0.036, -0.086), (0.036, 0.102), (-0.036, 0.102)]
                ]
            )
        loft("Bridge", rails, paint, smooth=True)
        box("Light bar", 0, 0.117, -2.405, 2.076, 0.055, 0.049, red, 0.016)
    bpy.context.scene.name = key + " blockout"
    bpy.ops.export_scene.gltf(filepath=str(out / (key + ".glb")), export_format="GLB")
    add_headlights(out / (key + ".glb"))
