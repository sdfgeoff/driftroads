use super::*;
use crate::track::Prop;
impl Render {
    fn beam(&mut self, a: Vec3, b: Vec3, delta: Vec3, color: u32) {
        self.quad(a, b, b + delta, a + delta, color);
    }
    pub(super) fn course(&mut self, t: &Track, eye: Vec3) {
        self.skyline(t, eye);
        for &(f, prop) in &t.props {
            let w = t.width;
            match prop {
                Prop::Skyline => {}
                Prop::Beacon => {
                    for side in [f.right(), f.forward()] {
                        self.beam(f.p - side * 0.45, f.p + side * 0.45, f.up() * 16., 0x161032);
                        for i in 0..5 {
                            let point = f.p + f.up() * (10. + i as f32 * 1.3);
                            self.beam(
                                point - side * 0.67,
                                point + side * 0.67,
                                f.up() * 0.63,
                                if i % 2 == 0 { PK } else { CY },
                            );
                        }
                    }
                }
                Prop::Portal => {
                    for side in [-1., 1.] {
                        let a = f.point(side * w, 0.);
                        let b = f.point(side * (w - 4.), 12.);
                        self.beam(a, b, f.right() * side * 1.3, 0x19152f);
                        self.beam(b, f.point(0., 12.), f.up() * 1.3, 0x19152f);
                        self.beam(a, b, -f.right() * side * 0.2, CY);
                        self.beam(b, f.point(0., 12.), -f.up() * 0.2, PK);
                    }
                }
                Prop::Halo => {
                    for j in 0..3 {
                        let ring = Frame {
                            p: f.p + f.forward() * j as f32 * 6.,
                            ..f
                        };
                        for i in 0..48 {
                            let radial = |k: i32, r: f32| {
                                let a = k as f32 * std::f32::consts::TAU / 48.;
                                ring.point(r * a.cos(), r * a.sin() + 3.)
                            };
                            let r = w + 2.;
                            self.quad(
                                radial(i, r),
                                radial(i + 1, r),
                                radial(i + 1, r + 1.),
                                radial(i, r + 1.),
                                0x1d1637,
                            );
                            self.quad(
                                radial(i, r),
                                radial(i + 1, r),
                                radial(i + 1, r - 0.23),
                                radial(i, r - 0.23),
                                if j == 1 { PK } else { CY },
                            );
                        }
                    }
                }
            }
        }
        // Cull spatially so returning and overhead pieces remain visible.
        for span in &t.road {
            let (a, b, i) = (span.start, span.end, span.index);
            if a.p.distance_squared(eye) > 300. * 300. {
                continue;
            }

            let w = t.width;
            let mut band = |l, r, y, color| {
                self.quad(
                    a.point(l, y),
                    a.point(r, y),
                    b.point(r, y),
                    b.point(l, y),
                    color,
                );
                self.uv(1., 0., 0., 0.);
            };
            band(-w, w, 0., if i % 4 == 0 { 0x161c39 } else { 0x10132c });
            for j in -5..=5 {
                let x = j as f32 * w / 6.;
                band(x, x + 0.042, 0.01, 0x264165);
            }
            let warning = span.launch;
            for side in [-1., 1.] {
                band(
                    w * side,
                    (w - 0.65) * side,
                    0.015,
                    if warning { 0xa03317 } else { 0x11618b },
                );
                band(
                    w * side,
                    (w - 0.22) * side,
                    0.025,
                    if warning { GOLD } else { CY },
                );
                if i % 6 < 3 {
                    band((w - 1.) * side, (w - 1.15) * side, 0.02, WHITE);
                }
            }
            if warning && i % 4 == 0 {
                band(-w, w, 0.03, GOLD);
            }
            let finish = span.finish;
            if finish {
                band(-w, w, 0.04, WHITE);
            }
            if span.landing {
                band(-w, w, 0.04, PK);
                self.beam(a.point(-w, 0.), a.point(w, 0.), -a.up(), PK);
            }
            for edge in [-w, w] {
                self.quad(
                    a.point(edge, 0.),
                    b.point(edge, 0.),
                    b.point(edge, -1.3),
                    a.point(edge, -1.3),
                    0x211341,
                );
                self.quad(
                    a.point(edge, -1.),
                    b.point(edge, -1.),
                    b.point(edge, -1.1),
                    a.point(edge, -1.1),
                    PK,
                );
                if i % 12 == 0 || finish {
                    let h = if finish { 7. } else { 2. };
                    self.beam(a.point(edge, 0.), a.point(edge, h), a.right() * 0.17, PK);
                }
            }
            if finish {
                self.beam(a.point(-w, 7.), a.point(w, 7.), a.up(), WHITE);
            }
        }
        for &(at, offset) in &t.blocks {
            let f = t.at(at);
            let p = f.point(offset - 4., 0.) - f.forward() * 0.8;
            let w = f.right() * 8.;
            let h = f.up() * 1.65;
            let d = f.forward() * 1.6;
            for (a, b) in [
                (p, p + w),
                (p + w, p + w + d),
                (p + w + d, p + d),
                (p + d, p),
            ] {
                self.beam(a, b, h, 0x481535);
                self.beam(a + h * 0.91, b + h * 0.91, h * 0.09, PK);
            }
            self.beam(p + h, p + h + w, d, 0x981a3f);
            for i in 0..7 {
                let a = p + f.right() * (i as f32 + 0.1) - f.forward() * 0.02;
                self.beam(a, a + f.right() * 0.48, f.rot * vec3(0.8, 1.46, 0.), GOLD);
            }
        }
    }
    fn skyline(&mut self, t: &Track, eye: Vec3) {
        for tower in &t.towers {
            let p = *tower;
            if (p - eye).length_squared() > 310. * 310. {
                continue;
            }
            let right = Vec3::X * 11.;
            let depth = Vec3::Z * 11.;
            for (a, b) in [
                (p, p + right),
                (p + right, p + right + depth),
                (p + right + depth, p + depth),
                (p + depth, p),
            ] {
                if (a - eye).dot((b - a).cross(Vec3::Y)) < 0. {
                    continue;
                }
                self.beam(
                    a,
                    b,
                    -Vec3::Y * 165.,
                    if a.z == b.z { 0x090b23 } else { 0x140f31 },
                );
                let light = if p.y > 12. { 0xde296e } else { 0x128daa };
                self.beam(a, b, Vec3::Y * 0.22, light);
                for k in 0..12 {
                    if (p.y as i32 + k) % 3 == 0 {
                        continue;
                    }
                    let v = Vec3::Y * (2. + k as f32 * 3.);
                    let front = (b - a).cross(Vec3::Y) * 0.005;
                    self.beam(
                        a.lerp(b, 0.1) - v - front,
                        a.lerp(b, 0.74) - v - front,
                        Vec3::Y * 0.33,
                        light,
                    );
                }
            }
            self.beam(p, p + right, depth, 0x191638);
        }
    }
}
