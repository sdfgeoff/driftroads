"""Fastback interior. Executed by fastback.py in the mesh generator context."""

part("Dash")
leather = material("Upholstery.Slate", "2b2e3b", 0.03, 0.52)
keymat = material("Switch.SoftTouch", "292a32", 0.13, 0.4)
satin = material("Alloy.Satin", "88919f", 0.72, 0.33)
thread = material("Stitch.Ice", "75939d", 0.02, 0.68)
screen = material("Piano.Display", "041621", 0.34, 0.13)
backlight = material("Dash.Legend", "bed0d7", 0.01, 0.35, 0.51)
vfd = material("Dash.VFD", "46edfa", 0.01, 0.3, 1.1)

# Labels use the same outlines across the two deliverables. The runtime's
# positive-Z chase convention is horizontally flipped relative to Blender.
font_cache = {}


def outlines(content):
    if content in font_cache:
        return font_cache[content]
    font = bpy.data.curves.new("Legend", "FONT")
    font.body = content
    font.resolution_u = 2 if game else 5
    font.fill_mode = "FRONT"
    font.space_character = 1.1
    source = bpy.data.objects.new("Typography", font)
    scene.collection.objects.link(source)
    temp = source.to_mesh()
    vs = [v.co.copy() for v in temp.vertices]
    fs = [tuple(t.vertices) for t in temp.loop_triangles]
    lo = V((min(v.x for v in vs), min(v.y for v in vs), 0))
    hi = V((max(v.x for v in vs), max(v.y for v in vs), 0))
    cache = ([(v - (lo + hi) * 0.5) / (hi.y - lo.y) for v in vs], fs)
    source.to_mesh_clear()
    bpy.data.objects.remove(source, do_unlink=True)
    bpy.data.curves.remove(font)
    font_cache[content] = cache
    return cache


def label(text, p, h, mat=backlight, up=Y, n=-Z):
    if text == "-":
        h *= 0.20
    verts, faces = outlines(text)
    a = up.cross(n).normalized() * (-1 if game else 1)
    mesh([p + (a * v.x + up * v.y) * h for v in verts], faces, mat, False, n)


def stitching(path, mat=thread, width=0.0011, axis=Y):
    for a, b in zip(path, path[1:]):
        strip([a, mix(a, b, 0.6)], axis * width, mat)


def dash_top(x):
    across = abs(x + 0.43)
    arch = 0.164 * (1 - ramp(0.163, 0.316, across)) + 0.018 * (1 - ramp(0.01, 0.29, across))
    return 0.327 + arch + 0.057 * (1 - ramp(0, 0.26, abs(x - 0.015))) + 0.016 * ramp(0.55, 0.81, abs(x))


def forehead(x):
    return (
        0.532
        - 0.074 * (1 - ramp(0.075, 0.25, abs(x - 0.015)))
        - 0.089 * ramp(0.575, 0.8, abs(x))
        - 0.044 * (1 - ramp(0.17, 0.332, abs(x + 0.43)))
    )


stations = sample(-0.804, 0.804, 90 if game else 186)


def fascia(x, i):
    h = dash_top(x)
    z = forehead(x)
    section = [
        (0.25, 1.075),
        (0.286, 0.979),
        (0.3, 0.893),
        (0.27 + h * 0.145, 0.8),
        (mix(0.301, h, 0.71), 0.722),
        (h - 0.012, mix(0.722, z, 0.63)),
        (h, z + 0.051),
        (h - 0.002, z + 0.021),
        (h - 0.009, z + 0.006),
        (h - 0.023, z - 0.002),
        (h - 0.032, z - 0.001),
        (h - 0.036, z + 0.009),
        ((h - 0.042), z + 0.027 + 0.117 * (1 - ramp(0.197, 0.318, abs(x + 0.43)))),
        (0.251, z + 0.034 + 0.117 * (1 - ramp(0.197, 0.318, abs(x + 0.43)))),
        (0.226, z + 0.014),
        (0.223, z - 0.006),
        (0.213, z - 0.01),
        (0.20, z - 0.007),
        (0.184, z + 0.006),
        (0.18, z + 0.036),
        (0.158, z + 0.056),
        (0.063, z + 0.081),
        (0.011, z + 0.139),
        (-0.025, z + 0.196),
        (-0.043, 0.856),
        (0.035, 1.04),
    ]
    y, d = section[i]
    return xyz(x, y, d)


for start, end, mat in [
    (0, 11, leather),
    (11, 12, black),
    (12, 14, carbon),
    (14, 17, satin),
    (17, 19, gloss),
    (19, 25, trim),
]:
    grid([[fascia(x, i) for i in range(start, end + 1)] for x in stations], mat)
for s in (-1, 1):
    poly([fascia(0.804 * s, i) for i in range(26)], leather, s * X)
# Thread follows the changing height of the curved instrument cowl.
for row in (7, 9):
    path = [fascia(x, row) + xyz(0, 0.0017, -0.0015) for x in sample(-0.8, 0.8, 165 if game else 319)]
    stitching(path, thread, axis=Z if row == 7 else Y)
tube([fascia(x, 17) - Z * 0.002 for x in stations], 0.0027, teal, 5)
# Driver binnacle with a tapered leather hood, stepped instrument recess,
# twin chronometer bezels and a shared OLED strip.
part("Binnacle")
for y, w, h, d, z, mat, r in [
    (0.376, 0.565, 0.198, 0.137, 0.618, trim, 0.068),
    (0.38, 0.554, 0.19, 0.053, 0.57, carbon, 0.065),
    (0.381, 0.542, 0.175, 0.022, 0.55, metal, 0.063),
    (0.381, 0.534, 0.167, 0.017, 0.546, black, 0.061),
    (0.383, 0.513, 0.143, 0.008, 0.542, screen, 0.058),
]:
    box(xyz(-0.43, y, z), (w, h, d), mat, r, k=5)
for x in (-0.608, -0.252):
    p = xyz(x, 0.384, 0.533)
    ring(p, -Z, 0.06, 0, black, 48)
    for outer, inner, depth, m in [
        (0.061, 0.059, 0.009, satin),
        (0.059, 0.055, 0.011, metal),
        (0.055, 0.052, 0.009, gloss),
        (0.052, 0.050, 0.006, teal),
        (0.05, 0.048, 0.004, carbon),
    ]:
        ring(p - depth * Z, -Z, outer, inner, m, 48)
    ring(p - Z * 0.007, -Z, 0.011, 0, satin, 20)
    ring(p - Z * 0.008, -Z, 0.008, 0, gloss, 20)
    for i, a in enumerate(sample(radians(-40), radians(220), 32)):
        v = xyz(cos(a), sin(a), 0)
        t = xyz(-v.y, v.x, 0)
        strip(
            [p + 0.046 * v - Z * 0.001, p + (0.037 if i % 4 == 0 else 0.042) * v - Z * 0.001],
            t * (0.002 if i % 4 == 0 else 0.001),
            warning if (i < 5 if game else i > 27) else white,
        )
        if i % 8 == 0:
            amount = (4 - i // 8 if game else i // 8) * (90 if x < -0.4 else 25)
            label(str(amount), p + 0.030 * v - Z * 0.001, 0.0056, backlight)
    label("KM/H" if x < -0.4 else "BOOST %", p - Y * 0.018 - Z * 0.001, 0.0043, teal)
    part("Needle." + ("L" if x < -0.43 else "R"))
    tube([p - Y * 0.012 - Z * 0.004, p + Y * 0.041 - Z * 0.004], 0.00165, warning, 5)
    part("Binnacle")
if game:
    label("km/h", xyz(-0.43, 0.433, 0.534), 0.012, vfd)
# Centre console tilted toward both occupants with a soft upper roll and
# integral side rails that run continuously back to the armrest.
part("Console")
radio = xyz(0.015, 0.255, 0.439)
up = xyz(0, 1, 0.28).normalized()
outward = xyz(0, 0.28, -1).normalized()


def facept(x, y, d=0):
    return radio + x * X + y * up + d * outward


def fascia_box(x, y, d, w, h, t, m, r=0.002):
    box(facept(x, y, d - t * 0.5), (w, h, t), m, r, outward, up, k=2)


def legend(text, x, y, d, h, mat=backlight):
    label(text, facept(x, y, d), h, mat, up, outward)


def dial(x, y, r, d, word, marker):
    p = facept(x, y, d)
    for j, (a, b, z, mat) in enumerate(
        [
            (1.22, 1.16, 0, black),
            (1.16, 1.04, 0.09, metal),
            (1.04, 0.96, 0.17, marker),
            (0.96, 0.96, 0.48, keymat),
            (0.96, 0.89, 0.57, satin),
            (0.9, 0.81, 0.58, carbon),
            (0.81, 0, 0.58, black),
        ]
    ):
        prev = [0.0, 0.0, 0.09, 0.17, 0.48, 0.57, 0.58][j]
        ring(p + outward * (r * prev), outward, a * r, b * r, mat, 28, r * (z - prev))
    for a in sample(0, tau, 15 if game else 35)[:-1]:
        v = (X * cos(a) + up * sin(a)) * r
        strip(
            [p + v + outward * r * 0.19, p + v + outward * r * 0.46],
            (-X * sin(a) + up * cos(a)) * 0.0018,
            metal,
        )
    legend(word, x, y, d + r * 0.60, r * 0.278, backlight)
    strip(
        [p + outward * r * 0.595 + up * r * 0.49, p + outward * r * 0.595 + up * r * 0.81],
        X * 0.0017,
        marker,
    )


# The central injection-moulded stack wraps the radio and uninterrupted
# centre vents. The climate module tucks under the radio, above the shifter.
fascia_box(0, -0.03, 0.001, 0.329, 0.324, 0.154, trim, 0.028)
fascia_box(0, -0.024, 0.005, 0.303, 0.283, 0.042, metal, 0.018)
fascia_box(0, -0.024, 0.008, 0.296, 0.275, 0.014, black, 0.014)
fascia_box(0, 0, 0.012, 0.284, 0.123, 0.014, keymat, 0.011)
fascia_box(0, 0.015, 0.014, 0.177, 0.065, 0.009, metal, 0.006)
fascia_box(0, 0.015, 0.016, 0.17, 0.059, 0.008, screen, 0.004)
# Stereo VFD with frequency, station, preset, signal and band.
sign = 1 if game else -1
legend("98.7", -sign * 0.035, 0.018, 0.017, 0.024, vfd)
legend("NIGHT FM", sign * 0.044, 0.025, 0.017, 0.009, white)
legend("STEREO", sign * 0.045, 0.003, 0.017, 0.006, vfd)
legend("FM1", -sign * 0.06, -0.006, 0.017, 0.005, teal)
for i in range(5):
    h = 0.002 + i * 0.0017
    fascia_box(sign * (0.002 + i * 0.0037), -0.006 + h * 0.5, 0.0175, 0.0019, h, 0.002, teal, 0)
fascia_box(0, 0.052, 0.014, 0.144, 0.004, 0.002, black, 0)
for s in (-1, 1):
    dial(s * 0.113, 0.014, 0.019, 0.014, "VOL" if s * sign < 0 else "TUNE", teal)
    for i, content in enumerate(("SRC", "BAND") if s * sign < 0 else ("SCAN", "SET")):
        x = s * (0.099 + 0.027 * i)
        fascia_box(x, -0.036, 0.017, 0.025, 0.022, 0.012, black)
        legend(content, x, -0.036, 0.018, 0.0047)
for i in range(6):
    x = sign * (i - 2.5) * 0.027
    fascia_box(x, -0.036, 0.016, 0.026, 0.027, 0.009, black, 0.003)
    fascia_box(x, -0.035, 0.019, 0.023, 0.022, 0.005, carbon, 0.002)
    legend(str(i + 1), x, -0.034, 0.020, 0.0085)
    if i == 2:
        fascia_box(x, -0.044, 0.020, 0.012, 0.0014, 0.002, vfd, 0)
fascia_box(0, -0.094, 0.013, 0.283, 0.058, 0.019, keymat, 0.009)
dial(-0.112, -0.093, 0.019, 0.014, "AUTO", vfd)
dial(0.112, -0.093, 0.019, 0.014, "A/C", warning)
fascia_box(0, -0.094, 0.015, 0.157, 0.041, 0.011, screen, 0.005)
legend("21.0", -sign * 0.054, -0.093, 0.016, 0.012, white)
legend("22.5", sign * 0.054, -0.093, 0.016, 0.012, white)
legend("SYNC", 0, -0.093, 0.016, 0.008, teal)
for i, text in enumerate(["MODE", "RECIRC", "FRONT", "REAR", "OFF"]):
    x = sign * (i - 2) * 0.052
    fascia_box(x, -0.143, 0.019, 0.047, 0.023, 0.018, carbon)
    legend(text, x, -0.143, 0.020, 0.0062)
    fascia_box(x, -0.136, 0.020, 0.012, 0.0015, 0.002, teal if i < 2 else metal, 0)


# Segmented directional louvres, cross vanes and knurled sliders.
def vent(p, w, h, n=-Z):
    u = Y if n == -Z else up

    def block(x, y, d, width, height, depth, mat, r=0.0):
        box(p + u * y + X * x + n * d, (width, height, depth), mat, r, n, u, k=2)

    block(0, 0, 0, w, h, 0.032, metal, 0.012)
    block(0, 0, 0.014, w - 0.008, h - 0.007, 0.012, black, 0.008)
    for i in range(6):
        block((i - 2.5) * w * 0.13, 0, 0.021, 0.004, h - 0.014, 0.004, carbon)
    for j in [-1, 0, 1]:
        block(0, j * h * 0.21, 0.023, w - 0.018, 0.004, 0.011, metal)
        block(0, j * h * 0.21, 0.028, w - 0.023, 0.0012, 0.002, satin)
    block(0, 0, 0.032, 0.037, 0.011, 0.008, gloss, 0.004)
    block(0, 0, 0.036, 0.025, 0.003, 0.003, satin)


for s in (-1, 1):
    vent(facept(s * 0.073, 0.087, -0.006), 0.137, 0.045, outward)
    box(xyz(s * 0.71, 0.261, 0.501), (0.163, 0.069, 0.098), trim, 0.016, k=3)
    vent(xyz(s * 0.71, 0.261, 0.464), 0.146, 0.057)
vent(xyz(0.402, 0.256, 0.557), 0.374, 0.061)
# Passenger glovebox with seam, release, brushed accent and dashboard end caps.
box(xyz(0.473, 0.096, 0.619), (0.52, 0.147, 0.084), leather, 0.033)
box(xyz(0.462, 0.144, 0.574), (0.111, 0.025, 0.016), black, 0.009)
box(xyz(0.462, 0.144, 0.563), (0.088, 0.01, 0.009), satin, 0.004)
for s in [-1, 1]:
    box(xyz(s * 0.806, 0.135, 0.647), (0.358, 0.315, 0.043), trim, 0.066, X * s, Y, k=6)
    box(xyz(s * 0.828, 0.135, 0.647), (0.299, 0.296, 0.015), keymat, 0.052, X * s, Y, k=6)
    for j in range(6):
        box(xyz(s * 0.836, 0.133 + j * 0.013, 0.647), (0.15, 0.006, 0.003), black, 0.003, X * s, Y)
    strip([xyz(0.717 * s, 0.214, 0.435), xyz(0.763 * s, 0.196, 0.291)], Y * 0.011, satin)
# Swept transmission tunnel. The rising front shoulders pass into the
# knee bolsters, while the rear section carries a padded centre armrest.
part("Tunnel")


def console(z, t):
    flare = ramp(0.16, 0.475, z)
    w = 0.119 + 0.057 * flare
    h = 0.031 + 0.114 * flare
    return xyz(w * cos(t), h - 0.076 + 0.076 * sin(t), z)


zs = sample(-0.548, 0.63, 26)
grid([[console(z, t) for t in sample(0, pi, 18)] for z in zs], leather, Y)
for s in [-1, 1]:
    grid([[console(z, pi if s == -1 else 0), xyz(s * 0.134, -0.307, z)] for z in zs], trim, X * s)
    tube([console(z, 0.71 if s == 1 else pi - 0.71) for z in zs], 0.005, satin, 6)
    tube([console(z, 0.92 if s == 1 else pi - 0.92) for z in zs], 0.0027, thread, 5)
box(xyz(0, 0.048, -0.317), (0.218, 0.112, 0.348), trim, 0.052, k=4)
for s in (-1, 1):
    stitching([xyz(s * 0.072, 0.103, z) for z in sample(-0.45, -0.171, 31)], thread, axis=X)


def boot(c, w, d, h, m):
    rings = []
    for j in range(8):
        t = j / 7
        r = (1 - 0.76 * t) * (0.83 + 0.15 * (j % 2))
        rings.append(
            [
                c
                + xyz(w * cos(a) * r, h * t + 0.007 * sin(3 * a) * sin(pi * t), d * sin(a) * r - t * 0.029)
                for a in sample(0, tau, 18)
            ]
        )
    grid(rings, m)
    tube(rings[0][:-1], 0.005, satin, 6, True)
    tube([row[2] for row in rings], 0.0018, thread, 5)
    tube([row[10] for row in rings], 0.0018, thread, 5)


gear = xyz(0.018, 0.046, 0.136)
box(gear - Y * 0.01, (0.163, 0.026, 0.172), gloss, 0.012)
boot(gear, 0.082, 0.082, 0.087, trim)
tube([gear + xyz(0, 0.077, -0.029), gear + xyz(0, 0.147, -0.04)], 0.015, chrome, 14)
ellipsoid(gear + xyz(0, 0.15, -0.04), (0.041, 0.039, 0.042), leather)
cap = gear + xyz(0, 0.190, -0.04)
tube([cap - Y * 0.005, cap], 0.021, satin, 24)
ring(cap + Y * 0.0002, Y, 0.019, 0, black, 24)
label("R 1 3 5", cap + xyz(0, 0.0005, 0.008), 0.0049, white, Z, Y)
label("2 4 6", cap + xyz(sign * 0.004, 0.0005, -0.008), 0.0049, white, Z, Y)
strip([cap + xyz(x, 0.0005, 0) for x in (-0.012, 0.012)], Z * 0.001, white)
for i in range(4):
    strip(
        [cap + xyz(sign * (i - 1.5) * 0.008, 0.0005, z) for z in (0.004, -0.004 if i else 0)],
        X * 0.001,
        white,
    )
parking = xyz(-0.083, 0.025, -0.061)
boot(parking, 0.036, 0.085, 0.05, trim)
tube([parking + xyz(0, 0.039, -0.035), parking + xyz(-0.034, 0.092, 0.121)], 0.015, carbon, 9)
tube([parking + xyz(-0.015, 0.06, 0.038), parking + xyz(-0.035, 0.095, 0.14)], 0.019, trim, 11)
tube([parking + xyz(-0.035, 0.095, 0.14), parking + xyz(-0.039, 0.099, 0.158)], 0.009, satin)
for s in [-1, 1]:
    box(xyz(s * 0.46, -0.295, 0.603), (0.532, 0.013, 0.613), seat, 0.006)
    for i in [-1, 1]:
        tube([xyz(s * 0.46 + i * 0.24, -0.286, z) for z in [0.32, 0.83]], 0.005, black)
for x, w, h in [(-0.53, 0.105, 0.11), (-0.358, 0.082, 0.159), (-0.643, 0.091, 0.194)]:
    n = xyz(0, 0.36, -1).normalized()
    pos = xyz(x, -0.188, 0.703 if x > -0.6 else 0.746)
    tube([pos, pos + xyz(0, 0.255, 0.155)], 0.016, metal, 8)
    box(pos, (w, h, 0.031), black, 0.014, n)
    box(pos + n * 0.017, (w - 0.012, h - 0.012, 0.012), satin, 0.005, n)
    for i in range(6):
        box(
            pos + n * 0.024 + xyz(0, 1, 0.36) * ((i - 2.5) * h * 0.124),
            (w * 0.69, 0.009, 0.007),
            black,
            0.003,
            n,
        )
# Steering column, turn signal stalks, wiper control and start switch.
part("Column")
center = pivot["Steering"]
tube([center + Z * 0.027, center + xyz(0, 0.043, 0.364)], 0.053, black, 18)
box(center + xyz(0, 0.016, 0.14), (0.155, 0.132, 0.192), leather, 0.051, k=4)
for s in [-1, 1]:
    a = center + xyz(s * 0.064, 0.033, 0.116)
    b = a + xyz(s * 0.135, 0.033, -0.025)
    tube([a, b], 0.009, black, 9)
    tube([b - X * s * 0.048, b + X * s * 0.016], 0.016, keymat, 12)
    tube([b, b + X * s * 0.004], 0.017, satin, 12)
    label("AUTO" if s < 0 else "SET", b + xyz(-s * 0.022, 0, -0.0165), 0.0055, white)
sw = xyz(-0.665, 0.145, 0.454)
tube([sw + Z * 0.116, sw], 0.032, trim, 20)
ring(sw - Z * 0.001, -Z, 0.032, 0.027, chrome)
ring(sw - Z * 0.002, -Z, 0.027, 0, darkred)
label("START", sw - Z * 0.004, 0.007, warning)
# A flat-bottomed rim with raised thumb grips and three swept load-bearing spokes.
part("Steering")
p = center


def rim(a):
    return p + xyz(0.173 * cos(a), 0.149 * max(-0.82, sin(a)), -0.021 * sin(a))


N = 56 if game else 104
rows = []
for a in sample(0, tau, N):
    b = (rim(a + 0.005) - rim(a - 0.005)).normalized()
    normal = b.cross(Z).normalized()
    grip = 0.006 * max(0, cos(2 * a - 0.02)) ** 6
    rows.append(
        [
            rim(a) + normal * (0.017 + grip) * cos(t) + Z * (0.019 + grip) * sin(t)
            for t in sample(0, tau, 9 if game else 18)
        ]
    )
grid(rows, trim)
for t in [0, pi]:
    tube([rim(t + a) + xyz(-0.014 * cos(t), 0, -0.01) for a in sample(-0.42, 0.49, 14)], 0.004, accent, 6)
    ellipsoid(rim(t) + xyz(-0.019 * cos(t), 0.018, 0), (0.026, 0.043, 0.017), trim)
for s in [-1, 1]:
    # Tapered spokes carry paired controls and detachable paddles.
    def spoke(path):
        for y, z, m in [(0.0, 0.013, metal), (0.002, -0.004, carbon)]:
            outline = [p + xyz(s * a, b + y, c + z) for a, b, c in path]
            poly(outline, m, -Z)
            grid([[v, v + Z * 0.013] for v in outline + [outline[0]]], m)

    spoke([(0.039, 0.031, -0.013), (0.159, 0.016, 0.001), (0.157, -0.018, 0), (0.065, -0.04, -0.014)])
    spoke([(0.055, -0.026, -0.011), (0.031, -0.024, -0.011), (0.012, -0.119, 0.019), (0.039, -0.12, 0.019)])
    box(p + xyz(s * 0.106, 0.0, -0.018), (0.064, 0.048, 0.02), gloss, 0.016, k=3)
    ring(p + xyz(s * 0.104, 0.001, -0.03), -Z, 0.018, 0.014, metal, 14)
    for i in [-1, 1]:
        label("+" if i > 0 else "-", p + xyz(0.104 * s, 0.01 * i, -0.032), 0.0055, backlight)
    box(p + xyz(s * 0.125, 0.046, 0.048), (0.027, 0.092, 0.016), satin, 0.009, k=3)
    label("+" if s > 0 else "-", p + xyz(s * 0.125, 0.075, 0.039), 0.01, black)


# Cast hub and soft trapezoidal airbag cover.
def shield(z, scale):
    return [p + xyz(x * scale * (1 + 3.0 * y), y * scale, z) for x, y in capsule(0.143, 0.119, 0.041, 6)]


grid(
    [
        shield(z, f) + [shield(z, f)[0]]
        for z, f in [(0.031, 0.9), (-0.012, 1.11), (-0.035, 1.04), (-0.044, 0.97), (-0.047, 0.86)]
    ],
    leather,
)
poly(shield(-0.047, 0.86), leather, -Z)
tube(shield(-0.044, 0.97), 0.0017, black, 5, True)
ring(p - Z * 0.048, -Z, 0.021, 0.018, satin, 20)
label("06", p - Z * 0.049, 0.012, chrome)
label("AIRBAG", p - Z * 0.048 - Y * 0.036, 0.004, thread)
tube([rim(t) for t in sample(pi / 2 - 0.047, pi / 2 + 0.047, 4)], 0.020, cyan, 10)
for a, b in [(0.15, 1.48), (1.66, 3.0), (3.3, 4.37), (5.07, 6.13)]:
    pts = [rim(t) - xyz(0.01 * cos(t), 0.01 * sin(t), 0.015) for t in sample(a, b, 22 if game else 42)]
    stitching(pts, thread, 0.0012, X)
