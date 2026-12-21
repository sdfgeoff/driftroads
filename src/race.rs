use glam::{vec3, Vec3};
use std::collections::VecDeque;
pub const DT: f32 = 1. / 120.;
pub struct Track {
    pub name: &'static str,
    pub width: f32,
    pub nodes: &'static [i8],
    pub gaps: &'static [(i32, i32)],
}
pub const TRACKS: [Track; 5] = [
    Track {
        name: "FIRST LIGHT",
        width: 12.,
        nodes: &[0, 0, 2, 0, -2, -2, 0, 2, 2, 0],
        gaps: &[(540, 556), (940, 958)],
    },
    Track {
        name: "VOLT SWITCH",
        width: 10.,
        nodes: &[0, 0, -3, 1, 1, 4, 0, -3, -3, 0, 3, 0],
        gaps: &[(410, 431), (950, 972)],
    },
    Track {
        name: "AIR MAIL",
        width: 9.,
        nodes: &[0, 0, 0, 3, 3, 0, 0, -3, -3, 1, 1, 0],
        gaps: &[(180, 202), (430, 455), (700, 726), (950, 977), (1200, 1228)],
    },
    Track {
        name: "KNIFE EDGE",
        width: 7.,
        nodes: &[0, 0, 4, 0, -4, 0, 0, 4, 0, -4, 0, 0, 3, 0],
        gaps: &[(690, 712), (1350, 1374)],
    },
    Track {
        name: "AFTERBURN",
        width: 8.,
        nodes: &[0, 0, 4, 4, -1, -1, -5, 0, 0, 5, 1, 1, -4, -4, 0, 4, 0],
        gaps: &[
            (300, 327),
            (560, 588),
            (950, 979),
            (1340, 1370),
            (1600, 1630),
        ],
    },
];
impl Track {
    pub fn end(&self) -> f32 {
        (self.nodes.len() - 1) as f32 * 128.
    }
    pub fn x(&self, z: f32) -> f32 {
        let u = z.clamp(0., self.end()) / 128.;
        let i = u as usize;
        let f = u.fract();
        let a = self.nodes[i] as f32;
        10. * (a
            + (self.nodes.get(i + 1).copied().unwrap_or(self.nodes[i]) as f32 - a)
                * f
                * f
                * (3. - 2. * f))
    }
    pub fn gap(&self, z: f32) -> Option<f32> {
        self.gaps
            .iter()
            .find(|&&(a, b)| z >= a as f32 && z < b as f32)
            .map(|&(_, b)| b as f32)
    }
}
#[derive(Default, Clone, Copy)]
pub struct Input {
    pub steer: f32,
    pub gas: bool,
    pub brake: bool,
    pub jump: bool,
}
// Keep the force and slip at emission time so old exhaust never changes
// shape or colour when the driver changes input.
pub struct TrailPoint {
    pub p: Vec3,
    pub yaw: f32,
    pub bank: f32,
    pub power: f32,
    pub slip: f32,
    pub boost: bool,
    pub flap: f32,
}
impl TrailPoint {
    pub fn wing(&self, side: f32) -> f32 {
        (self.slip.abs() - side * self.slip * 0.35).clamp(0., 1.)
    }
}
#[derive(Debug)]
pub struct Chassis {
    pub name: &'static str,
    pub steering: f32,
    pub turn_rate: f32,
    pub acceleration: f32,
    pub cruise: f32,
    pub boost_speed: f32,
    pub grip: f32,
}
pub static FASTBACK: Chassis = Chassis {
    name: "Fastback Tuner",
    steering: 0.78,
    turn_rate: 13.,
    acceleration: 48.,
    cruise: 60.,
    boost_speed: 88.,
    grip: 10.,
};
impl Default for &'static Chassis {
    fn default() -> Self {
        &FASTBACK
    }
}

#[derive(Default)]
pub struct Car {
    pub chassis: &'static Chassis,
    pub p: Vec3,
    pub v: Vec3,
    pub yaw: f32,
    pub bank: f32,
    pub wait: f32,
    pub boost: f32,
    pub charge: f32,
    pub flap: f32,
    pub braking: bool,
    boost_held: bool,
    pub timed: bool,
    pub impact: f32,
    pub air: bool,
    pub trail: VecDeque<TrailPoint>,
    pub thrust: f32,
    slip: f32,
    pub falls: u32,
    held: bool,
    grip: f32,
    safe: f32,
    reset: f32,
}
impl Car {
    pub fn new(x: f32) -> Self {
        Self {
            p: vec3(x, 0., 0.),
            grip: 1.,
            charge: 4.,
            ..Self::default()
        }
    }
    pub fn boost_kick(&self) -> Vec3 {
        if self.boost <= 0. {
            return Vec3::ZERO;
        }
        let t = 1.15 - self.boost;
        let envelope = (-7.5 * t).exp();
        vec3(
            (t * 104.).sin() * 0.104,
            (t * 139.).cos() * 0.082,
            -0.48 * (t * 11.).cos(),
        ) * envelope
    }
    pub fn speed(&self) -> f32 {
        self.v.x.hypot(self.v.z) * 3.6
    }
    fn emit(&mut self, k: Input) {
        let speed = (self.speed() / 280.).min(1.);
        let drive = if k.brake {
            0.
        } else if self.air {
            0.22
        } else if self.boost > 0. {
            1.
        } else if self.speed() < 180. {
            0.72
        } else {
            0.46
        };
        self.thrust += (drive - self.thrust) * DT * 18.;
        let lateral = self.v.x * self.yaw.cos() - self.v.z * self.yaw.sin();
        let slip = (-lateral / 15. - self.bank * speed * 0.86).clamp(-1., 1.);
        self.slip += (slip - self.slip) * DT * 22.;
        let power = (speed.sqrt() * (0.17 + 0.96 * self.thrust)).min(1.);
        self.trail.push_front(TrailPoint {
            p: self.p,
            yaw: self.yaw,
            bank: self.bank,
            power,
            slip: self.slip,
            boost: self.boost > 0.,
            flap: self.flap,
        });
        self.trail.truncate(164);
    }
    pub fn progress(&self) -> f32 {
        if self.wait > 0. {
            self.safe
        } else {
            self.p.z
        }
    }
    pub fn ai(&self, t: &Track) -> Input {
        let z = self.p.z;
        let look = 6. + self.v.z * 0.23;
        let target = t.x(z + look) + 1.6;
        let angle = ((target - self.p.x) / look).atan();
        Input {
            steer: (angle / self.chassis.steering).clamp(-1., 1.),
            jump: t
                .gaps
                .iter()
                .any(|&(a, _)| (0.0..11.0).contains(&(a as f32 - z))),
            gas: self.boost == 0.
                && self.charge >= 1.
                && !self.air
                && angle.abs() < 0.14
                && self.v.z > 48.
                && !self.boost_held,
            brake: false,
        }
    }
    fn step(&mut self, t: &Track, k: Input) {
        if self.wait > 0. {
            self.wait -= DT;
            // Drag keeps the wreck in view below the lip.
            self.v.z *= 1. - DT * 3.5;
            self.v.x *= 1. - DT * 2.;
            self.v.y -= 36. * DT;
            self.p += self.v * DT;
            self.bank += DT * 3.2;
            self.yaw += DT * 1.4;
            self.thrust = 0.;
            self.trail.pop_back();
            if self.wait < DT * 0.5 {
                let reset = self.reset;
                let falls = self.falls;
                let charge = self.charge;
                *self = Self {
                    chassis: self.chassis,
                    ..Self::new(t.x(self.reset))
                };
                self.p.z = reset;
                self.safe = reset;
                self.falls = falls;
                self.charge = charge;
                self.boost_held = k.gas;
            }
            return;
        }
        self.impact = (self.impact - DT).max(0.);
        self.boost = (self.boost - DT).max(0.);
        self.braking = k.brake && !self.air;
        self.flap += (if self.braking { 1. } else { 0. } - self.flap) * DT * 13.;
        if self.braking {
            self.boost = 0.;
        }
        if k.gas
            && !self.boost_held
            && !k.brake
            && !self.air
            && self.boost == 0.
            && self.charge >= 1.
        {
            self.charge -= 1.;
            self.boost = 1.15;
        }
        self.boost_held = k.gas;
        if !self.air && self.boost == 0. && self.v.z > 35. {
            let slope = (t.x(self.p.z + 1.) - t.x(self.p.z - 1.)) * 0.5;
            let aligned = (self.v.x / self.v.z - slope).abs() < 0.18;
            self.charge = (self.charge
                + DT * if aligned && slope.abs() > 0.14 {
                    0.63
                } else {
                    0.16
                })
            .min(4.);
        }
        let old = self.p;
        self.yaw += (k.steer * self.chassis.steering - self.yaw) * DT * self.chassis.turn_rate;
        self.bank += (-k.steer * 0.55 - self.bank) * DT * 7.;
        if k.jump && !self.held && !self.air {
            self.timed = t
                .gaps
                .iter()
                .any(|&(a, _)| (0.0..8.).contains(&(a as f32 - self.p.z)));
            self.v.y = 12.;
            self.air = true;
        }
        self.held = k.jump;
        if self.air {
            self.v.y -= 30. * DT;
        } else {
            self.grip = (self.grip + DT * 4.).min(1.);
            let speed = if k.brake {
                24.
            } else if self.boost > 0. {
                self.chassis.boost_speed
            } else {
                self.chassis.cruise
            };
            self.v.z += (speed * self.yaw.cos() - self.v.z).clamp(
                -46. * DT,
                if self.boost > 0. {
                    102. * DT
                } else {
                    self.chassis.acceleration * DT
                },
            );
            self.v.x += (self.v.z * self.yaw.tan() - self.v.x) * DT * self.chassis.grip * self.grip;
        }
        self.p += self.v * DT;
        let z = self.p.z;
        if self.p.y <= 0. {
            if let Some(end) = t.gap(z) {
                self.fall(end + 4.);
            } else if (self.p.x - t.x(z)).abs() > t.width {
                self.fall(self.safe);
            } else {
                if self.air {
                    if self.timed {
                        self.boost = 1.15;
                    }
                    self.timed = false;
                    self.grip = 0.;
                }
                self.air = false;
                self.p.y = 0.;
                self.v.y = 0.;
                self.safe = z;
            }
        }
        if self.wait == 0. && self.p != old {
            self.emit(k);
        }
    }
    fn fall(&mut self, reset: f32) {
        self.wait = 1.6;
        self.reset = reset;
        self.falls += 1;
        self.air = true;
        self.boost = 0.;
        self.timed = false;
        self.v.z *= 0.63;
    }
}
pub fn tick(cars: &mut [Car; 2], t: &Track, keys: [Input; 2]) {
    let [a, b] = cars;
    a.step(t, keys[0]);
    b.step(t, keys[1]);
    if a.wait > 0. || b.wait > 0. {
        return;
    }
    let delta = b.p - a.p;
    if delta.y.abs() > 1.3 {
        return;
    }
    let dx = 2.3 - delta.x.abs();
    let dz = 4.1 - delta.z.abs();
    if dx > 0. && dz > 0. {
        let n = if dx < dz {
            Vec3::X * delta.x.signum()
        } else {
            Vec3::Z * delta.z.signum()
        };
        let push = n * dx.min(dz) * 0.5;
        a.p -= push;
        b.p += push;
        let impulse = n * ((a.v - b.v).dot(n).max(0.) * 0.8 + 2.);
        a.impact = 0.19;
        b.impact = 0.19;
        a.v -= impulse;
        b.v += impulse;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn courses() {
        for t in &TRACKS {
            let mut c = Car::new(2.);
            for _ in 0..12000 {
                c.step(t, c.ai(t));
                if c.p.z >= t.end() {
                    break;
                }
            }
            assert!(
                c.p.z >= t.end() && c.falls == 0,
                "{} {} {}",
                t.name,
                c.p.z,
                c.falls
            );
        }
    }
    #[test]
    fn flight() {
        let mut c = Car::new(0.);
        c.v.z = 30.;
        for _ in 0..60 {
            c.step(
                &TRACKS[0],
                Input {
                    jump: true,
                    steer: 1.,
                    ..Default::default()
                },
            );
        }
        assert!(c.yaw > 0.7 && c.p.x == 0. && c.v.z == 30.);
    }
    #[test]
    fn miss() {
        let mut c = Car::new(-20.);
        c.p.z = 540.;
        for _ in 0..193 {
            c.step(&TRACKS[0], Input::default())
        }
        assert_eq!(c.p.z, 560.);
        assert_eq!(c.v, Vec3::ZERO);
    }
    #[test]
    fn bump() {
        let mut c = [Car::new(-1.), Car::new(1.)];
        tick(&mut c, &TRACKS[0], [Input::default(); 2]);
        assert!(c[0].v.x < 0. && c[1].v.x > 0.);
    }
}

#[test]
fn duels_finish_on_every_track() {
    for t in &TRACKS {
        let mut cars = [Car::new(-2.), Car::new(2.)];
        for _ in 0..14400 {
            let keys = [cars[0].ai(t), cars[1].ai(t)];
            tick(&mut cars, t, keys);
            if cars.iter().any(|c| c.p.z >= t.end()) {
                break;
            }
        }
        assert!(cars.iter().any(|c| c.p.z >= t.end()), "{}", t.name);
    }
}

#[test]
fn falls_below_the_road_before_reset() {
    let mut c = Car::new(13.);
    c.v.z = 72.;
    for _ in 0..60 {
        c.step(&TRACKS[0], Input::default());
    }
    assert!(c.wait > 0. && c.p.y < -3. && c.bank.abs() > 1.);
}
#[test]
fn late_launch_rewards_only_a_successful_landing() {
    let t = &TRACKS[0];
    for (speed, success) in [(72., true), (19., false)] {
        let mut c = Car::new(-20.);
        c.p.z = 535.;
        c.v.z = speed;
        for _ in 0..98 {
            c.step(
                t,
                Input {
                    jump: true,
                    ..Default::default()
                },
            );
        }
        assert_eq!(c.boost > 0., success);
        assert_eq!(c.wait > 0., !success);
    }
}

#[test]
fn exhaust_preserves_throttle_history() {
    let mut car = Car::new(0.);
    car.v = vec3(3., 12., 4.);
    assert_eq!(car.speed(), 18.);
    car.v.z = 72.;
    for _ in 0..32 {
        car.step(
            &TRACKS[0],
            Input {
                gas: true,
                ..Default::default()
            },
        );
    }
    let full = car.trail[0].power;
    for _ in 0..20 {
        car.step(
            &TRACKS[0],
            Input {
                brake: true,
                ..Default::default()
            },
        );
    }
    assert!(car.trail[0].power < full * 0.3);
    assert_eq!(car.trail[20].power, full);
    let idle = car.trail[0].power;
    car.v = Vec3::ZERO;
    car.emit(Input::default());
    assert!(car.trail[0].power < idle);
}

#[test]
fn wing_trails_mirror_through_turns() {
    let mut left = Car::new(0.);
    let mut right = Car::new(0.);
    for _ in 0..12 {
        left.v.z = 60.;
        right.v.z = 60.;
        left.step(
            &TRACKS[0],
            Input {
                steer: -1.,
                ..Default::default()
            },
        );
        right.step(
            &TRACKS[0],
            Input {
                steer: 1.,
                ..Default::default()
            },
        );
    }
    let l = &left.trail[0];
    let r = &right.trail[0];
    assert_eq!(l.wing(1.), r.wing(-1.));
    assert!(l.wing(1.) > l.wing(-1.));
}

#[test]
fn boost_requires_a_fresh_press_and_cannot_be_spent_in_flight() {
    let mut car = Car::new(0.);
    let press = Input {
        gas: true,
        ..Default::default()
    };
    for _ in 0..115 {
        car.step(&TRACKS[0], press);
    }
    assert!(car.speed() > 310.);
    for _ in 0..32 {
        car.step(&TRACKS[0], press);
    }
    assert_eq!(car.boost, 0.);
    assert!((3.0..3.1).contains(&car.charge));
    car.step(
        &TRACKS[0],
        Input {
            jump: true,
            ..Default::default()
        },
    );
    let energy = car.charge;
    let v = car.v.z;
    car.step(&TRACKS[0], press);
    assert_eq!(car.v.z, v);
    assert_eq!(car.charge, energy);
}

#[test]
fn empty_cells_and_brakes_limit_boost() {
    let mut c = Car::new(0.);
    let key = Input {
        gas: true,
        ..Default::default()
    };
    c.charge = 0.;
    c.step(&TRACKS[0], key);
    assert_eq!(c.boost, 0.);
    c.charge = 1.;
    c.step(&TRACKS[0], Input::default());
    c.step(&TRACKS[0], key);
    assert_eq!(c.charge, 0.);
    assert!(c.boost > 0.);
    c.step(
        &TRACKS[0],
        Input {
            brake: true,
            ..Default::default()
        },
    );
    assert!(c.flap > 0. && c.boost == 0.);
}

#[test]
fn matching_the_bend_recharges_faster_than_crossing_it() {
    let t = &TRACKS[0];
    let z = 192.;
    let slope = (t.x(z + 1.) - t.x(z - 1.)) * 0.5;
    let earned = |heading: f32| {
        let mut c = Car::new(t.x(z));
        c.charge = 0.;
        c.p.z = z;
        c.v = vec3(heading * 60., 0., 60.);
        c.step(t, Input::default());
        c.charge
    };
    assert!(earned(slope) > 3. * earned(0.));
}

#[test]
fn shake_is_a_short_impulse_and_rival_trail_spans_a_second() {
    let mut car = Car::new(0.);
    car.v.z = 60.;
    assert_eq!(car.boost_kick(), Vec3::ZERO);
    car.step(
        &TRACKS[0],
        Input {
            gas: true,
            ..Default::default()
        },
    );
    let kick = car.boost_kick().length();
    assert!(kick > 0.4);
    for _ in 0..60 {
        car.step(&TRACKS[0], Input::default());
    }
    assert!(car.boost_kick().length() < kick * 0.04);
    for _ in 0..64 {
        car.step(&TRACKS[0], Input::default());
    }
    assert!(car.trail[0].p.z - car.trail[120].p.z > 80.);
}
