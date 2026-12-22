# Evaluated once per side in the generator's +Z-forward frame.
part("Nose")
for j in range(7):
    h = -0.234 + 0.024 * j
    span = 0.509 - 0.008 * j
    strip([xyz(s * x, h, 2.42) for x in sample(0, span, 15)], Y * 0.004, metal)
for j in range(1, 18):
    strip([xyz(s * j * 0.027, -0.252, 2.419), xyz(s * j * 0.025, -0.069, 2.419)], s * X * 0.004, carbon)
# The slanted piers carry the painted brow into the splitter.
for k in (-1, 1):
    rows = []
    for u in sample(0, 1, 12):
        x = mix(0.536, 0.461, u) if k < 0 else mix(0.818, 0.855, u)
        y = mix(-0.278, -0.047, u)
        rows.append(
            [
                xyz(s * (x + dx), y, 2.453 + d + 0.019 * u)
                for dx, d in [
                    (-0.04, -0.08),
                    (-0.028, -0.012),
                    (-0.022, 0),
                    (0.022, 0),
                    (0.028, -0.012),
                    (0.04, -0.08),
                ]
            ]
        )
    grid(rows, lip if k < 0 else carbon, Z)
box(xyz(s * 0.67, -0.118, 2.407), (0.297, 0.079, 0.079), gloss, 0.021)
box(xyz(s * 0.67, -0.118, 2.449), (0.273, 0.049, 0.011), amber, 0.012)
for j in range(12):
    box(xyz(s * (0.548 + j * 0.022), -0.118, 2.456), (0.003, 0.036, 0.003), bronze)
for y in [-0.235, -0.21, -0.185]:
    box(xyz(s * 0.67, y, 2.414), (0.288, 0.007, 0.054), carbon)
# Lamp well, flush lid and projector yoke. Closed lens rake compensates
# the hinge travel, leaving one degree of downward aim on deployment.
part("Nose")
box(xyz(s * 0.619, -0.042, 1.995), (0.292, 0.021, 0.49), black, 0.009)
part("Lamp." + lab)
pivot["Lamp." + lab] = deck(1.77, 0.619)
cap = [
    [deck(z, u * corner(z)) + Y * 0.002 for u in sample(0.598, 0.917, 6)]
    for z in sample(1.776, 2.215, 12)
]
grid(cap, upper, Y)
angle = radians(29)
axis = Z * cos(angle) - Y * sin(angle)
vertical = Y * cos(angle) + Z * sin(angle)
bottom = [[p - vertical * (0.036 + 0.145 * i / 12) for p in row] for i, row in enumerate(cap)]
for i, n in [(0, -s * X), (-1, s * X)]:
    grid([[a[i], b[i]] for a, b in zip(cap, bottom)], gloss, n)
skirt = [[v - Y * (0.015 + 0.096 * i / 12) for v in row] for i, row in enumerate(bottom)]
for i, n in [(0, -s * X), (-1, s * X)]:
    grid([[a[i], b[i]] for a, b in zip(bottom, skirt)], gloss, n)
grid([bottom[-1], skirt[-1]], black, Z)
grid(skirt, black, -Y)
grid([cap[0], bottom[0]], black, -Z)
grid([cap[-1], bottom[-1]], gloss, axis)
p = cap[-1][3] - vertical * 0.092
box(p + axis * 0.006, (0.252, 0.155, 0.022), black, 0.021, axis)
box(p + axis * 0.016, (0.235, 0.125, 0.012), chrome, 0.024, axis)
box(p + axis * 0.022, (0.225, 0.115, 0.009), metal, 0.018, axis)


# One rectangular inset projector per pod. The shallow rolled trim
# frames the illuminated face without changing the optical axis.
def lens_loop(w, h, r, depth):
    return [p + X * x + vertical * y + axis * depth for x, y in capsule(w, h, r, 4)]


bezel = [
    lens_loop(*profile)
    for profile in [
        (0.229, 0.118, 0.019, 0.026),
        (0.221, 0.109, 0.018, 0.035),
        (0.211, 0.096, 0.015, 0.032),
    ]
]
grid([row + [row[0]] for row in bezel], bronze)
poly(bezel[-1], head, axis)
for dx in [-0.068, 0.0, 0.068]:
    strip([p + X * dx + vertical * y + axis * 0.033 for y in [-0.044, 0.044]], X * 0.002, chrome)
for dx in [-0.111, 0.111]:
    for dy in [-0.064, 0.064]:
        ring(p + X * dx + vertical * dy + axis * 0.018, axis, 0.004, 0, metal, 8)
