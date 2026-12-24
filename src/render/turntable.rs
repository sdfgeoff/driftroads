use super::*;

impl Render {
    pub(super) fn route(&mut self, t: &Track, x: f32, w: f32, width: f32) {
        self.rect(x - 32., 109., w + 64., 486., 0x0a1027);
        let title_size = 3.2_f32.min(w / self.text_width(&t.name, 1.));
        self.text(x, 137., title_size, &t.name, WHITE);
        self.hud(width);

        // Rotate the miniature in world space. Keep one scale for a full
        // revolution so that long straights do not pump the camera.
        let samples = || {
            t.road
                .iter()
                .filter(|s| s.index >= 0 && (s.index as f32) < t.end())
        };
        let (lo, hi) = samples()
            .map(|s| s.start.p)
            .fold((Vec3::ZERO, Vec3::ZERO), |(a, b), p| (a.min(p), b.max(p)));
        let origin = (lo + hi) * 0.5;
        let radius = samples()
            .map(|s| {
                let d = s.start.p - origin;
                d.x.hypot(d.z)
            })
            .fold(1., f32::max)
            + t.width * 1.5;
        let floor = lo.y - radius * 0.055;
        let pitch = 0.42_f32;
        let scale = (w * 0.48 / radius).min(162. / (pitch.sin() * radius + (hi.y - lo.y) * 0.5));
        let transform = Mat4::from_translation(vec3(x + w * 0.5, 354., 0.))
            * Mat4::from_scale(vec3(scale, -scale, 0.4 / radius))
            * Mat4::from_rotation_x(pitch)
            * Mat4::from_rotation_y(1.27 + self.rig.clock * 0.38)
            * Mat4::from_translation(-origin);
        let matrix = Mat4::orthographic_rh_gl(0., width, 720., 0., -1., 1.) * transform;
        let base = vec3(origin.x, floor, origin.z);
        let unit = 1. / scale;
        for i in 0..144 {
            let spoke = |j| {
                let a = std::f32::consts::TAU * j as f32 / 144.;
                vec3(a.cos(), 0., a.sin()) * radius
            };
            let a = spoke(i);
            let b = spoke(i + 1);
            let drop = Vec3::Y * unit * 11.;
            self.quad(
                base + a,
                base + b,
                base + b - drop,
                base + a - drop,
                0x162e50,
            );
            self.quad(base, base + a, base + b, base, 0x111d39);
            for r in [0.33, 0.66, 0.96, 1.] {
                let top = base + Vec3::Y * unit * 0.2;
                let inner = r - (if r == 1. { 2.8 } else { 1.6 }) * unit / radius;
                self.quad(
                    top + a * r,
                    top + b * r,
                    top + b * inner,
                    top + a * inner,
                    if r == 1. { 0x3087a7 } else { 0x1b3456 },
                );
            }
            if i % 3 == 0 {
                let top = base + Vec3::Y * unit * 0.35;
                let r = if i % 12 == 0 { 0.89 } else { 0.94 };
                self.quad(
                    top + a * r,
                    top + a * 0.96,
                    top + b * 0.96,
                    top + b * r,
                    if i % 12 == 0 { CY } else { 0x315781 },
                );
            }
        }
        let half = t.width.max(6.5 * unit);
        let depth = unit * 4.5;
        for s in samples() {
            let a = s.start;
            let b = s.end;
            let band = |f: Frame, side: f32, y: f32| f.point(side * half, y);
            for side in [-1., 1.] {
                self.quad(
                    band(a, side, 0.),
                    band(b, side, 0.),
                    band(b, side, -depth),
                    band(a, side, -depth),
                    0x1c65a3,
                );
                self.quad(
                    band(a, side, 0.),
                    band(b, side, 0.),
                    band(b, 0.69 * side, 0.),
                    band(a, 0.69 * side, 0.),
                    CY,
                );
            }
            self.quad(
                band(a, -0.69, 0.),
                band(b, -0.69, 0.),
                band(b, 0.69, 0.),
                band(a, 0.69, 0.),
                0x276599,
            );
            self.quad(
                band(a, -1., -depth),
                band(b, -1., -depth),
                band(b, 1., -depth),
                band(a, 1., -depth),
                0x144870,
            );
        }
        for strip in &t.strips {
            let p = |s, x| {
                t.at(strip.at + s)
                    .point(strip.offset * half / t.width + x, unit * 0.7)
            };
            for side in [-1., 1.] {
                let x = side * 3. * unit;
                self.quad(p(0., x), p(5., 0.), p(15., 0.), p(10., x), GOLD);
            }
        }
        let time = self.rig.clock;
        for (at, offset) in t.blocks.iter().copied().chain(
            t.hazards
                .iter()
                .filter(|h| matches!(h.motion, crate::track::Motion::Pendulum))
                .map(|h| (h.at, h.pose(time).0)),
        ) {
            let f = t.at(at);
            let p = f.point(offset * half / t.width, 0.);
            let a = f.right() * half * 0.6;
            let up = f.up() * unit * 11.;
            self.quad(p - a, p + a, p + a + up, p - a + up, PK);
        }
        for h in &t.hazards {
            if let crate::track::Motion::Rotor { offset } = h.motion {
                let f = t.at(h.at);
                let hub = f.point(offset * half / t.width, 10. * unit);
                for blade in h.blades(f, time, offset) {
                    let d = blade.right() * 1.6 * unit;
                    let tip = hub - blade.up() * 9. * unit;
                    self.quad(hub - d, hub + d, tip + d, tip - d, CY);
                }
            }
        }
        for &(start, end) in &t.gaps {
            for s in [start, end] {
                let f = t.at(s);
                let a = f.point(-half, unit * 0.5);
                let b = f.point(half, unit * 0.5);
                let d = f.forward() * unit * 2.;
                self.quad(a - d, b - d, b + d, a + d, GOLD);
            }
        }
        let mut labels = Vec::new();
        for (s, label, color) in [(0., "Start", CY), (t.end(), "Finish", PK)] {
            let p = t.at(s).p;
            let tip = p + Vec3::Y * unit * 32.;
            for axis in [Vec3::X, Vec3::Z] {
                let d = axis * unit * 1.4;
                self.quad(p - d, p + d, tip + d, tip - d, color);
            }
            labels.push((transform.transform_point3(tip), label, color));
        }
        self.draw(matrix, program::Batch::Flat);
        for (p, label, color) in labels {
            let cx = p.x.clamp(x + 8., x + w - 8.);
            let y = p.y.clamp(207., 510.);
            self.rect(cx - 37., y - 24., 74., 25., 0x070c1e);
            self.center(cx, y - 21., 1.85, label, color);
        }
        let scale = (w / 450.).min(1.) * 2.2;
        self.text(
            x,
            545.,
            scale,
            &format!("{} m", t.end().round() as i32),
            WHITE,
        );
        self.text(
            x + w * 0.29,
            545.,
            scale,
            &format!(
                "{} gap{}",
                t.gaps.len(),
                if t.gaps.len() == 1 { "" } else { "s" }
            ),
            GOLD,
        );
        self.text(
            x + w * 0.62,
            545.,
            scale,
            &format!("{} hazards", t.blocks.len() + t.hazards.len()),
            PK,
        );
    }
}
