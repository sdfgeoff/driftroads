// Vehicle coordinates: +Z nose, +Y up. Mirrored sections share the same
// engine and wing mounts as the particles in the chase view.
use super::*;
use std::f32::consts::{PI, TAU};
pub(super) const ENGINE: Vec3 = vec3(0.96, -0.047, -2.24);
pub(super) const TIP: Vec3 = vec3(1.51, 0.47, -2.05);
const CARBON: u32 = 0x151729;
const ALLOY: u32 = 0x828ca8;

struct Body<'a> {
    renderer: &'a mut Render,
    pos: Vec3,
    rotation: Quat,
    side: f32,
}
impl Body<'_> {
    fn face(&mut self, vertices: [Vec3; 4], color: u32, rough: f32, metal: f32) {
        let [a, b, c, d] =
            vertices.map(|p| self.pos + self.rotation * (p * vec3(self.side, 1., 1.)));
        self.renderer.quad(a, b, c, d, color);
        self.renderer.uv(rough, metal, 0., 0.);
    }
    fn light(&mut self, points: [Vec3; 4], color: u32) {
        self.face(points, color, -1., 0.);
    }
    fn trim(&mut self, points: [Vec3; 4]) {
        self.face(points, CARBON, 0.51, 0.14);
    }
    fn shell(&mut self, paint: u32, light: u32) {
        // Centre tub with a narrow waist and dropped splitter.
        let tub = [
            (-2.01, 0.64, 0.12),
            (-1.38, 0.86, 0.23),
            (-0.45, 0.81, 0.27),
            (0.65, 0.77, 0.19),
            (1.65, 0.85, 0.04),
            (2.48, 0.52, -0.13),
        ]
        .map(|(z, w, h)| {
            [
                vec3(0., h, z),
                vec3(w, h - 0.08, z),
                vec3(w + 0.08, -0.22, z),
                vec3(w * 0.82, -0.36, z),
                vec3(0., -0.36, z),
            ]
        });
        for pair in tub.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            for j in 0..4 {
                let q = [a[j], a[j + 1], b[j + 1], b[j]];
                if j == 0 {
                    self.face(q, paint, 0.25, 0.64)
                } else {
                    self.trim(q)
                }
            }
        }
        for ring in [tub[0], tub[5]] {
            self.trim([ring[0], ring[1], ring[2], ring[4]]);
            self.trim([ring[2], ring[3], ring[4], ring[4]]);
        }
        // Engine nacelles taper into separate front blades.
        let pods = [
            (-2.1, 0.96, 0.385, 0.29),
            (-1.62, 0.99, 0.422, 0.38),
            (-0.96, 0.97, 0.409, 0.36),
            (-0.18, 0.94, 0.267, 0.14),
            (0.56, 0.91, 0.268, 0.105),
            (1.28, 0.92, 0.32, 0.15),
            (1.93, 0.87, 0.285, 0.055),
            (2.36, 0.77, 0.24, -0.094),
        ]
        .map(|(z, x, r, h)| {
            [
                vec3(x - r, h - 0.15, z),
                vec3(x - r * 0.52, h - 0.05, z),
                vec3(x + r * 0.48, h, z),
                vec3(x + r, h - 0.13, z),
                vec3(x + r * 0.93, -0.19, z),
                vec3(x + r * 0.55, -0.33, z),
                vec3(x - r * 0.78, -0.31, z),
                vec3(x - r, -0.14, z),
            ]
        });
        for (i, pair) in pods.windows(2).enumerate() {
            let [a, b] = [pair[0], pair[1]];
            for j in 0..8 {
                let k = (j + 1) % 8;
                let quad = [a[j], a[k], b[k], b[j]];
                if j < 3 || (j == 3 && i != 3) {
                    self.face(quad, paint, 0.22, 0.68);
                } else {
                    self.trim(quad);
                }
            }
            let edge = |p: [Vec3; 8], t: f32| p[2].lerp(p[3], t) + vec3(0.005, 0.005, 0.);
            if i != 3 {
                self.light(
                    [edge(a, 0.12), edge(a, 0.32), edge(b, 0.32), edge(b, 0.12)],
                    light,
                );
            }
        }
        for end in [pods[0], pods[7]] {
            for j in 1..7 {
                self.trim([end[0], end[j], end[j + 1], end[0]]);
            }
        }
        let nose = pods[7];
        self.light(
            [nose[0], nose[2], nose[3], nose[0] - Vec3::Y * 0.05].map(|v| v + Vec3::Z * 0.009),
            WHITE,
        );
        self.face(
            [
                vec3(0., -0.31, 2.55),
                vec3(1.16, -0.29, 2.38),
                vec3(1.15, -0.29, 1.65),
                vec3(0., -0.3, 2.),
            ],
            CARBON,
            0.31,
            0.56,
        );
        self.light(
            [
                vec3(0.52, -0.28, 2.49),
                vec3(1.16, -0.26, 2.38),
                vec3(1.16, -0.3, 2.38),
                vec3(0.52, -0.32, 2.49),
            ],
            light,
        );
        // Suspended side sill and recessed intake vanes.
        self.face(
            [
                vec3(1.31, -0.28, -1.17),
                vec3(1.32, -0.22, -0.83),
                vec3(1.20, -0.20, 1.18),
                vec3(1.13, -0.31, 1.46),
            ],
            paint,
            0.27,
            0.53,
        );
        self.light(
            [
                vec3(1.32, -0.25, -1.04),
                vec3(1.32, -0.28, -1.04),
                vec3(1.21, -0.27, 1.23),
                vec3(1.21, -0.24, 1.23),
            ],
            light,
        );
        // Dark trapezoid cutouts carry angled cooling vanes on both flanks.
        self.trim([
            vec3(1.397, -0.14, -1.58),
            vec3(1.417, 0.175, -1.66),
            vec3(1.382, 0.08, -0.81),
            vec3(1.331, -0.14, -0.42),
        ]);
        for i in 0..4 {
            let z = -1.59 + i as f32 * 0.18;
            let x = 1.43 - i as f32 * 0.012;
            let hi = vec3(x, 0.114 - i as f32 * 0.012, z);
            let lo = vec3(x - 0.016, -0.115, z + 0.19);
            self.face(
                [hi, hi + Vec3::Z * 0.052, lo + Vec3::Z * 0.052, lo],
                ALLOY,
                0.29,
                0.81,
            );
        }
        for i in 0..4 {
            let z = -0.48 + i as f32 * 0.18;
            let a = vec3(1.26, -0.17, z);
            let b = vec3(1.26, 0.065, z - 0.19);
            self.face(
                [a, b, b + Vec3::Z * 0.046, a + Vec3::Z * 0.046],
                ALLOY,
                0.34,
                0.8,
            );
        }
    }
    fn canopy(&mut self, paint: u32) {
        // Continuous elliptical glass dome with a narrow structural spine.
        let sample = |i: usize, j: usize| {
            let t = i as f32 * PI / 22.;
            let a = j as f32 * PI / 24.;
            vec3(
                0.684 * t.sin() * a.sin(),
                0.122 + 0.49 * t.sin() * a.cos(),
                0.28 - 1.55 * t.cos(),
            )
        };
        for i in 0..22 {
            for j in 0..12 {
                let points = [
                    sample(i, j),
                    sample(i, j + 1),
                    sample(i + 1, j + 1),
                    sample(i + 1, j),
                ];
                if j == 11
                    || (8..=11).contains(&i) && j < 6
                    || j == 5 && (5..=15).contains(&i)
                    || i == 7 && j >= 5
                    || i == 12 && j >= 5
                {
                    self.face(points, paint, 0.21, 0.6);
                } else {
                    self.face(points, 0x071122, 0.1, 0.);
                    // Interpolate the analytic dome normals using stereographic coordinates.
                    let base = self.renderer.data.len() - 48;
                    for (k, id) in [0, 1, 2, 0, 2, 3].into_iter().enumerate() {
                        let normal = self.rotation
                            * ((points[id] - vec3(0., 0.122, 0.28))
                                * vec3(
                                    self.side / 0.684f32.powi(2),
                                    1. / 0.49f32.powi(2),
                                    1. / 1.55f32.powi(2),
                                ))
                            .normalize();
                        let u = base + k * 8 + 6;
                        self.renderer.data[u] = 5. + normal.x / (1. + normal.y);
                        self.renderer.data[u + 1] = normal.z / (1. + normal.y);
                    }
                }
            }
        }
    }
    fn rear(&mut self, c: &Car, paint: u32, light: u32) {
        // A divided air brake lifts and fans out under braking.
        let lift = c.flap;
        let tip = TIP + Vec3::Y * lift * 0.24;
        let a = vec3(0.42, 0.43 + lift * 0.23, -1.85);
        let b = tip;
        let d = vec3(0.62, 0.42, -1.54);
        let e = vec3(1.37, 0.43, -1.63);
        self.trim([a, b, e, d]);
        self.trim([a - Vec3::Y * 0.047, b - Vec3::Y * 0.047, e, d]);
        let root = vec3(0.51, 0.18, -1.6);
        self.trim([root, a, a + vec3(0.08, 0., 0.1), root + Vec3::Z * 0.18]);
        self.face(
            [
                b,
                e,
                e + vec3(-0.08, 0.15, -0.21),
                b + vec3(-0.05, 0.17, -0.09),
            ],
            paint,
            0.26,
            0.64,
        );
        self.light(
            [a, b, b - Vec3::Y * 0.045, a - Vec3::Y * 0.045],
            if c.braking { 0xff2012 } else { light },
        );
        self.trim([a, d, d - Vec3::Y * 0.18, a - Vec3::Y * (0.23 + lift * 0.23)]);
        for i in 0..5 {
            let z = -1.91 + i as f32 * 0.15;
            let y = 0.19 + i as f32 * 0.023;
            self.face(
                [
                    vec3(0., y, z),
                    vec3(0.52, y - 0.04, z),
                    vec3(0.53, y - 0.06, z + 0.096),
                    vec3(0., y - 0.02, z + 0.096),
                ],
                CARBON,
                0.33,
                0.62,
            );
        }
        for i in 0..3 {
            let x = 0.09 + i as f32 * 0.185;
            self.trim([
                vec3(x, -0.11, -2.04),
                vec3(x, -0.38, -2.28),
                vec3(x, -0.41, -1.3),
                vec3(x, -0.18, -1.27),
            ]);
            self.face(
                [
                    vec3(x, -0.11, -2.04),
                    vec3(x, -0.38, -2.28),
                    vec3(x + 0.03, -0.38, -2.28),
                    vec3(x + 0.03, -0.11, -2.04),
                ],
                ALLOY,
                0.44,
                0.7,
            );
        }
        self.light(
            [
                vec3(0.03, 0.016, -2.023),
                vec3(0.56, 0.098, -2.023),
                vec3(0.56, 0.032, -2.023),
                vec3(0.03, -0.05, -2.023),
            ],
            if c.braking { 0xff7360 } else { 0xff163d },
        );
        // Recessed annular thrusters with two stepped metal lips.
        let ring = |i: usize, r: f32, z: f32| {
            let phi = (i as f32 + 0.5) * TAU / 16.;
            ENGINE + vec3(0.365 * r * phi.cos(), 0.27 * r * phi.sin(), z)
        };
        let exhaust = if c.boost > 0. { GOLD } else { light };
        for i in 0..16 {
            for (outer, inner, z0, z1, col, rough) in [
                (1.06, 0.97, 0.15, 0.01, ALLOY, 0.24),
                (0.97, 0.81, 0.01, 0., CARBON, 0.4),
                (0.81, 0.66, 0., 0.01, exhaust, -1.),
                (0.66, 0.39, 0.01, 0.10, 0x222239, 0.36),
                (
                    0.39,
                    0.,
                    0.10,
                    0.10,
                    if c.thrust > 0.6 { WHITE } else { exhaust },
                    -1.,
                ),
            ] {
                self.face(
                    [
                        ring(i, outer, z0),
                        ring(i + 1, outer, z0),
                        ring(i + 1, inner, z1),
                        ring(i, inner, z1),
                    ],
                    col,
                    rough,
                    0.74,
                );
            }
        }
    }
}
impl Render {
    pub(super) fn car(&mut self, c: &Car, color: u32) {
        let paint = if color == CY { 0x2784ab } else { 0xc12e62 };
        for side in [-1., 1.] {
            let mut body = Body {
                renderer: self,
                pos: c.p + Vec3::Y * 0.83,
                rotation: Quat::from_rotation_y(c.yaw) * Quat::from_rotation_z(c.bank),
                side,
            };
            body.shell(paint, color);
            body.canopy(paint);
            body.rear(c, paint, color);
        }
    }
}
