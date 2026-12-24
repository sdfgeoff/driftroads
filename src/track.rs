//! Author pieces in their incoming socket's coordinate system. Compile once
//! into an arc-length table shared by the simulation, minimap and renderer.
use glam::{vec3, Mat3, Quat, Vec3};
use serde::Deserialize;
use std::{f32::consts::TAU, sync::LazyLock};

pub const RUNOUT: i32 = 144;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Course {
    name: String,
    width: f32,
    #[serde(default)]
    sky: Option<String>,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum Asset {
    Straight(f32),
    Bezier {
        control: [f32; 3],
        handle: [f32; 3],
        end: [f32; 3],
    },
    Turn {
        degrees: f32,
        #[serde(default)]
        rise: f32,
        #[serde(default)]
        bank: f32,
        radius: f32,
    },
    Loop {
        radius: f32,
        shift: f32,
    },
    Gap(f32),
    Barrier(f32),
    BoostStrip {
        offset: f32,
        #[serde(default)]
        ahead: f32,
    },
    Pendulum {
        period: f32,
        phase: f32,
    },
    Rotor {
        offset: f32,
        period: f32,
        phase: f32,
    },
    Slalom {
        #[serde(default)]
        ahead: f32,
        offset: f32,
        count: usize,
        spacing: f32,
    },
    Scenery(Prop),
    Place {
        prop: Prop,
        #[serde(default)]
        offset: [f32; 3],
        #[serde(default)]
        roll: f32,
    },
}

#[derive(Copy, Clone, Deserialize)]
pub enum Prop {
    Portal,
    Halo,
    Skyline,
    Beacon,
}

#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub p: Vec3,
    pub rot: Quat,
}
impl Frame {
    pub fn right(self) -> Vec3 {
        self.rot * Vec3::X
    }
    pub fn up(self) -> Vec3 {
        self.rot * Vec3::Y
    }
    pub fn forward(self) -> Vec3 {
        self.rot * Vec3::Z
    }
    pub fn point(self, x: f32, y: f32) -> Vec3 {
        self.p + self.right() * x + self.up() * y
    }
    pub fn local(self, p: Vec3) -> Vec3 {
        self.rot.conjugate() * (p - self.p)
    }
}

#[derive(Clone, Copy)]
pub struct RoadSpan {
    pub index: i32,
    pub start: Frame,
    pub end: Frame,
    pub landing: bool,
    pub finish: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sky {
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    pub sun: [f32; 3],
    pub halo: [f32; 3],
    pub lower: [f32; 3],
    pub upper: [f32; 3],
}
static SKIES: LazyLock<std::collections::HashMap<String, Sky>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/skies.json")).expect("invalid skies.json")
});

pub const BALL_RADIUS: f32 = 2.45;
pub const PIVOT: f32 = 14.;
pub const HUB: f32 = 10.6;
pub const BLADE: Vec3 = Vec3::new(1., 5.15, 0.5);
#[derive(Clone, Copy)]
pub enum Motion {
    Pendulum,
    Rotor { offset: f32 },
}

pub struct Hazard {
    pub at: f32,
    pub motion: Motion,
    period: f32,
    phase: f32,
}
impl Hazard {
    // Rotor period is the interval between consecutive blade passes.
    pub fn angle(&self, time: f32) -> f32 {
        let cycle = time / self.period + self.phase;
        match self.motion {
            Motion::Pendulum => 0.78 * (TAU * cycle).sin(),
            Motion::Rotor { offset } => -offset.signum() * (cycle - cycle.round()) * TAU / 3.,
        }
    }
    pub fn pose(&self, time: f32) -> (f32, f32) {
        let (sin, cos) = self.angle(time).sin_cos();
        match self.motion {
            Motion::Pendulum => (11.4 * sin, PIVOT - 11.4 * cos),
            Motion::Rotor { offset } => (offset + 2. * BLADE.y * sin, HUB - 2. * BLADE.y * cos),
        }
    }
    pub fn blades(&self, road: Frame, time: f32, offset: f32) -> [Frame; 3] {
        let hub = road.point(offset, HUB);
        let angle = self.angle(time);
        std::array::from_fn(|i| {
            let rot = road.rot * Quat::from_rotation_z(angle + i as f32 * TAU / 3.);
            Frame {
                p: hub - rot * Vec3::Y * BLADE.y,
                rot,
            }
        })
    }
}

pub struct BoostStrip {
    pub at: f32,
    pub offset: f32,
}
impl BoostStrip {
    pub const HALF_WIDTH: f32 = 3.;
    pub const LENGTH: f32 = 20.;
    pub fn contains(&self, s: f32, x: f32) -> bool {
        (self.at..self.at + Self::LENGTH).contains(&s)
            && (self.offset - x).abs() <= Self::HALF_WIDTH
    }
}

pub struct Track {
    pub sky: &'static Sky,
    pub name: String,
    pub width: f32,
    pub gaps: Vec<(f32, f32)>,
    pub hazards: Vec<Hazard>,
    pub strips: Vec<BoostStrip>,
    pub blocks: Vec<(f32, f32)>,
    pub towers: Vec<Vec3>,
    pub road: Vec<RoadSpan>,
    pub props: Vec<(Frame, Prop)>,
    samples: Vec<(f32, Frame)>,
}
pub static TRACKS: LazyLock<Vec<Track>> = LazyLock::new(|| {
    let list: Vec<Course> =
        serde_json::from_str(include_str!("../assets/tracks.json")).expect("track asset list");
    list.into_iter().map(Track::compile).collect()
});

impl Track {
    fn compile(course: Course) -> Self {
        let name = course.sky.as_deref().unwrap_or("sunset");
        let sky = SKIES
            .get(name)
            .unwrap_or_else(|| panic!("Unknown sky {name} on {}", course.name));
        let mut t = Self {
            sky,
            name: course.name,
            width: course.width,
            gaps: vec![],
            hazards: vec![],
            strips: vec![],
            blocks: vec![],
            towers: vec![],
            road: vec![],
            props: vec![],
            samples: vec![(0., Frame::default())],
        };
        assert!(t.width > 0.);
        for piece in course.assets {
            let (s, start) = *t.samples.last().unwrap();
            match piece {
                Asset::Pendulum { period, phase } | Asset::Rotor { period, phase, .. } => {
                    assert!(period >= 1.5 && t.width >= 10.);
                    t.hazards.push(Hazard {
                        at: s,
                        period,
                        phase,
                        motion: if let Asset::Rotor { offset, .. } = piece {
                            assert!(offset != 0. && offset.abs() < t.width);
                            Motion::Rotor { offset }
                        } else {
                            Motion::Pendulum
                        },
                    });
                }
                Asset::BoostStrip { offset, ahead } => {
                    assert!(ahead >= 0. && offset.abs() + BoostStrip::HALF_WIDTH <= t.width - 1.);
                    t.strips.push(BoostStrip {
                        at: s + ahead,
                        offset,
                    });
                }
                Asset::Barrier(x) => t.blocks.push((s, x)),
                Asset::Slalom {
                    ahead,
                    offset,
                    count,
                    spacing,
                } => {
                    assert!(spacing > 0. && count > 0 && offset.abs() + 4. <= t.width);
                    for i in 0..count {
                        t.blocks.push((
                            s + ahead + i as f32 * spacing,
                            if i % 2 == 0 { offset } else { -offset },
                        ));
                    }
                }
                Asset::Scenery(prop) => t.props.push((start, prop)),
                Asset::Place { prop, offset, roll } => {
                    assert!(
                        !matches!(prop, Prop::Skyline),
                        "Skyline spans the entire course"
                    );
                    t.props.push((
                        Frame {
                            p: start.p + start.rot * Vec3::from(offset),
                            rot: start.rot * Quat::from_rotation_z(roll.to_radians()),
                        },
                        prop,
                    ));
                }
                Asset::Straight(len) | Asset::Gap(len) => {
                    assert!(len > 0.);
                    if matches!(piece, Asset::Gap(_)) {
                        t.gaps.push((s, s + len));
                    }
                    t.samples.push((
                        s + len,
                        Frame {
                            p: start.p + start.forward() * len,
                            ..start
                        },
                    ));
                }
                Asset::Bezier {
                    control,
                    handle,
                    end,
                } => {
                    let (a, b, c) = (Vec3::from(control), Vec3::from(handle), Vec3::from(end));
                    assert!(
                        a.normalize().abs_diff_eq(Vec3::Z, 0.0001),
                        "entry tangent must follow socket"
                    );
                    let mut rot = Quat::IDENTITY;
                    t.curve(start, a.length() + a.distance(b) + b.distance(c), |u| {
                        let v = 1. - u;
                        let p = a * (3. * v * v * u) + b * (3. * v * u * u) + c * (u * u * u);
                        let tangent =
                            (a * (v * v) + (b - a) * (2. * v * u) + (c - b) * (u * u)).normalize();
                        // Parallel transport avoids a world-up singularity on vertical sections.
                        rot = (Quat::from_rotation_arc(rot * Vec3::Z, tangent) * rot).normalize();
                        Frame { p, rot }
                    });
                }
                Asset::Turn {
                    radius,
                    degrees,
                    rise,
                    bank,
                } => {
                    assert!(radius > t.width && degrees != 0.);
                    let angle = degrees.to_radians();
                    let run = radius * angle.abs();
                    t.curve(start, run + rise.abs(), |u| {
                        let a = u * angle;
                        // Ease grade and camber back to zero at both sockets.
                        let height = rise * u * u * (3. - 2. * u);
                        let pitch = (rise * 6. * u * (1. - u)).atan2(run);
                        let roll = bank.to_radians()
                            * angle.signum()
                            * (u * std::f32::consts::PI).sin().powi(2);
                        Frame {
                            p: vec3(1. - a.cos(), 0., a.sin()) * (radius * angle.signum())
                                + Vec3::Y * height,
                            rot: Quat::from_rotation_y(a)
                                * Quat::from_rotation_x(-pitch)
                                * Quat::from_rotation_z(-roll),
                        }
                    });
                }
                Asset::Loop { radius, shift } => {
                    assert!(radius > t.width && shift.abs() > t.width * 2.);
                    t.curve(start, TAU * radius + shift.abs(), |u| {
                        let a = u * TAU;
                        let (sin, cos) = a.sin_cos();
                        let p = vec3(
                            shift * u * u * (3. - 2. * u),
                            radius * (1. - cos),
                            radius * sin,
                        );
                        let up = vec3(0., cos, -sin);
                        let f =
                            vec3(shift * 6. * u * (1. - u) / (radius * TAU), sin, cos).normalize();
                        Frame {
                            p,
                            rot: Quat::from_mat3(&Mat3::from_cols(up.cross(f), up, f)).normalize(),
                        }
                    });
                }
            }
        }
        assert!(t.end() > 0.);
        t.strips.sort_by(|a, b| a.at.total_cmp(&b.at));
        for strip in &t.strips {
            let end = strip.at + BoostStrip::LENGTH;
            assert!(
                end <= t.end() && t.gaps.iter().all(|&(a, b)| end <= a || strip.at >= b),
                "Boost strip off road on {}",
                t.name
            );
        }
        t.blocks.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(t
            .blocks
            .iter()
            .all(|&(at, _)| at < t.end() && t.gap(at).is_none()));
        // Include exact asset boundaries, even for fractional distances.
        let mut cuts: Vec<_> = (-48..=t.end().ceil() as i32 + RUNOUT)
            .map(|i| i as f32)
            .collect();
        cuts.push(t.end());
        for &(a, b) in &t.gaps {
            cuts.extend([a, b]);
        }
        cuts.sort_by(f32::total_cmp);
        cuts.dedup();
        for pair in cuts.windows(2) {
            let [from, to] = [pair[0], pair[1]];
            if t.gap(from).is_some() {
                continue;
            }
            t.road.push(RoadSpan {
                index: from.floor() as i32,
                start: t.at(from),
                end: t.at(to),
                landing: t.gaps.iter().any(|&(_, b)| b == from),
                finish: from == t.end(),
            });
        }
        if t.props.iter().any(|(_, p)| matches!(p, Prop::Skyline)) {
            // Scatter in world space and keep the footprint clear of every
            // section, including those that double back or pass overhead.
            let path: Vec<_> = (0..=t.end().ceil() as i32 + RUNOUT)
                .step_by(8)
                .map(|s| t.at(s as f32).p * vec3(1., 0., 1.))
                .collect();
            let lo = path.iter().copied().fold(Vec3::ZERO, Vec3::min);
            let hi = path.iter().copied().fold(Vec3::ZERO, Vec3::max);
            for i in (lo.x / 23.) as i32 - 10..=(hi.x / 23.) as i32 + 10 {
                for j in (lo.z / 23.) as i32 - 10..=(hi.z / 23.) as i32 + 10 {
                    let seed =
                        (i as u32).wrapping_mul(1627667) ^ (j as u32).wrapping_mul(2654435761);
                    let pos = vec3(
                        (i * 23) as f32 + (seed % 7) as f32,
                        0.,
                        (j * 23) as f32 + ((seed >> 9) % 7) as f32,
                    );
                    let dist = path
                        .iter()
                        .map(|p| pos.distance_squared(*p))
                        .fold(f32::INFINITY, f32::min);
                    if dist < 230. * 230. {
                        let h = if dist < (t.width + 36.).powi(2) {
                            -80. + (seed % 21) as f32
                        } else {
                            ((seed >> 15) % 75) as f32 - 31.
                        };
                        t.towers.push(pos + vec3(-5.5, h, -5.5));
                    }
                }
            }
        }
        t
    }
    fn curve(&mut self, start: Frame, bound: f32, mut evaluate: impl FnMut(f32) -> Frame) {
        let steps = (bound * 2.).ceil() as usize;
        for i in 1..=steps {
            let local = evaluate(i as f32 / steps as f32);
            let f = Frame {
                p: start.p + start.rot * local.p,
                rot: (start.rot * local.rot).normalize(),
            };
            let (s, last) = *self.samples.last().unwrap();
            let next = s + last.p.distance(f.p);
            assert!(
                next > s && f.rot.is_finite(),
                "degenerate piece on {}",
                self.name
            );
            self.samples.push((next, f));
        }
    }
    pub fn end(&self) -> f32 {
        self.samples.last().unwrap().0
    }
    pub fn at(&self, s: f32) -> Frame {
        let i = self.samples.partition_point(|&(d, _)| d < s);
        if i == 0 || i == self.samples.len() {
            let (d, f) = self.samples[i.saturating_sub(1)];
            return Frame {
                p: f.p + f.forward() * (s - d),
                ..f
            };
        }
        let (a, l) = self.samples[i - 1];
        let (b, r) = self.samples[i];
        let u = (s - a) / (b - a);
        Frame {
            p: l.p.lerp(r.p, u),
            rot: l.rot.slerp(r.rot, u),
        }
    }
    // Local projection keeps branch identity where a course overlaps itself.
    pub fn project(&self, p: Vec3, near: f32, window: f32) -> f32 {
        let mut s = near;
        for _ in 0..5 {
            let frame = self.at(s);
            let along = (p - frame.p).dot(frame.forward());
            if along.abs() < 0.0001 {
                break;
            }
            s = (s + along).clamp(near - window, near + window);
        }
        s
    }
    pub fn gap(&self, s: f32) -> Option<f32> {
        self.gaps
            .iter()
            .find(|&&(a, b)| s >= a && s < b)
            .map(|&(_, b)| b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn course(assets: Vec<Asset>) -> Track {
        Track::compile(Course {
            name: "test".into(),
            sky: None,
            width: 8.,
            assets,
        })
    }
    #[test]
    fn climbing_spiral_banks_inward_and_exits_level() {
        for sign in [-1., 1.] {
            let t = course(vec![Asset::Turn {
                degrees: sign * 360.,
                radius: 75.,
                rise: 38.,
                bank: 32.,
            }]);
            let mid = t.at(t.end() * 0.5);
            assert!((mid.p.y - 19.).abs() < 0.01);
            assert!(mid.forward().y > 0.1);
            assert!(mid.up().x * sign < -0.5);
            let exit = t.at(t.end());
            assert!(exit.p.abs_diff_eq(Vec3::Y * 38., 0.001));
            assert!(exit.up().abs_diff_eq(Vec3::Y, 0.001));
            assert!(exit.forward().abs_diff_eq(Vec3::Z, 0.001));
        }
    }

    #[test]
    fn separated_road_sections_leave_room_for_cars() {
        // Sample the centre and both sides of each deck, including loop exits.
        for t in TRACKS.iter() {
            let sections: Vec<_> = t.road.iter().step_by(4).collect();
            for (i, a) in sections.iter().enumerate() {
                for b in sections.iter().skip(i + 14) {
                    if a.start.p.distance_squared(b.start.p) > (2. * t.width + 10.).powi(2) {
                        continue;
                    }
                    for x in -2..=2 {
                        for y in -2..=2 {
                            let p = a.start.point(x as f32 * t.width / 2., 0.);
                            let q = b.start.point(y as f32 * t.width / 2., 0.);
                            assert!(
                                p.distance(q) > 10.,
                                "{} near {} and {}",
                                t.name,
                                a.index,
                                b.index
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn bezier_and_props_use_incoming_frame() {
        let t = course(vec![
            Asset::Turn {
                degrees: 90.,
                rise: 0.,
                bank: 0.,
                radius: 50.,
            },
            Asset::Place {
                prop: Prop::Beacon,
                offset: [2., 4., 7.],
                roll: 90.,
            },
            Asset::Bezier {
                control: [0., 0., 30.],
                handle: [12., 16., 60.],
                end: [12., 16., 90.],
            },
        ]);
        let socket = t.at(50. * std::f32::consts::FRAC_PI_2);
        assert!(socket.forward().abs_diff_eq(Vec3::X, 0.001));
        assert!(t.props[0].0.p.abs_diff_eq(vec3(57., 4., 48.), 0.001));
        assert!(t.props[0].0.up().abs_diff_eq(Vec3::Z, 0.001));
        assert!(t.at(t.end()).p.abs_diff_eq(vec3(140., 16., 38.), 0.001));
        assert!(t.end() > 50. * std::f32::consts::FRAC_PI_2 + 90.);
    }
    #[test]
    fn local_projection_stays_on_branch_at_repeated_position() {
        let t = course(vec![
            Asset::Straight(100.),
            Asset::Turn {
                degrees: 360.,
                rise: 0.,
                bank: 0.,
                radius: 60.,
            },
            Asset::Straight(100.),
        ]);
        let entry = 100.;
        let exit = t.end() - 100.;
        let p = t.at(entry).p;
        assert!(p.distance(t.at(exit).p) < 0.001);
        for s in [entry, exit] {
            assert!((t.project(p, s - 0.5, 3.) - s).abs() < 0.001);
        }
    }
    #[test]
    fn fractional_gap_has_exact_mesh_edges() {
        let t = course(vec![
            Asset::Straight(52.25),
            Asset::Gap(18.3),
            Asset::Straight(100.),
        ]);
        let (a, b) = t.gaps[0];
        assert!(t
            .road
            .iter()
            .all(|span| span.end.p.z <= a || span.start.p.z >= b));
        assert_eq!(
            t.road.iter().find(|span| span.landing).unwrap().start.p.z,
            b
        );
        assert_eq!(
            t.road.iter().find(|span| span.finish).unwrap().start.p.z,
            t.end()
        );
    }
    #[test]
    fn frames_are_orthonormal_and_continuous() {
        for t in TRACKS.iter() {
            let mut prev = t.at(0.);
            for step in 1..=(t.end() * 2.) as usize {
                let next = t.at(step as f32 * 0.5);
                assert!(next.rot.is_normalized() && next.p.is_finite());
                assert!(next.up().dot(prev.up()) > 0.999);
                assert!(next.forward().dot(prev.forward()) > 0.999);
                assert!((next.p.distance(prev.p) - 0.5).abs() < 0.002);
                prev = next;
            }
        }
    }
}
