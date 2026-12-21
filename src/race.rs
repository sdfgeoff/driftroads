use glam::{vec3, Vec3};
use std::collections::VecDeque;
pub const DT: f32 = 1. / 120.;
pub use crate::track::{Frame, Track, TRACKS};
use glam::Quat;
#[derive(Default, Clone, Copy)]
pub struct Input {
    pub steer: f32,
    pub gas: bool,
    pub overdrive: bool,
    pub brake: bool,
    pub jump: bool,
}
// Keep the force and slip at emission time so old exhaust never changes
// shape or colour when the driver changes input.
pub struct TrailPoint {
    pub p: Vec3,
    pub rotation: Quat,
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
    pub turn_rate: f32,

    pub acceleration: f32,
    pub cruise: f32,
    pub throttle_speed: f32,
    pub multiplier: f32,
    pub duration: f32,
    pub grip: f32,
}
pub const FASTBACK: Chassis = Chassis {
    name: "Fastback Tuner",
    turn_rate: 2.0,

    acceleration: 48.,
    cruise: 60.,
    throttle_speed: 76.,
    multiplier: 1.29,
    duration: 1.15,
    grip: 10.,
};
pub static CHASSIS: [Chassis; 5] = [
    FASTBACK,
    Chassis {
        name: "Longbow",
        throttle_speed: 83.,
        grip: 7.5,
        multiplier: 1.18,
        duration: 1.45,
        ..FASTBACK
    },
    Chassis {
        name: "Crossfire",
        throttle_speed: 72.,
        grip: 14.,
        multiplier: 1.38,
        duration: 0.95,
        ..FASTBACK
    },
    Chassis {
        name: "Revenant",
        throttle_speed: 80.,
        grip: 9.,
        multiplier: 1.24,
        duration: 1.05,
        ..FASTBACK
    },
    Chassis {
        name: "Sundowner",
        throttle_speed: 74.,
        grip: 11.,
        multiplier: 1.25,
        duration: 1.65,
        ..FASTBACK
    },
];
impl Chassis {
    pub fn boost_speed(&self) -> f32 {
        self.throttle_speed * self.multiplier
    }
}
impl Default for &'static Chassis {
    fn default() -> Self {
        &CHASSIS[0]
    }
}

#[derive(Default)]
pub struct Car {
    pub chassis: &'static Chassis,
    pub p: Vec3,
    pub v: Vec3,
    pub yaw: f32,
    pub road: Frame,
    pub distance: f32,
    launch_up: Vec3,
    pub wheel: f32,
    pub camera_yaw: f32,
    pub finish: Option<f32>,
    elapsed: f32,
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
    pub fn place(&mut self, t: &Track, s: f32, offset: f32) {
        self.distance = s;
        self.safe = s;
        self.road = t.at(s);
        self.p = self.road.point(offset, 0.);
        self.yaw = 0.;
        self.camera_yaw = 0.;
    }
    pub fn facing(&self) -> Quat {
        self.road.rot * Quat::from_rotation_y(self.yaw)
    }
    pub fn rotation(&self) -> Quat {
        self.facing() * Quat::from_rotation_z(self.bank)
    }
    pub fn height(&self) -> f32 {
        self.road.local(self.p).y
    }
    pub fn boost_kick(&self) -> Vec3 {
        if self.boost <= 0. {
            return Vec3::ZERO;
        }
        let t = self.chassis.duration - self.boost;
        let envelope = (-7.5 * t).exp();
        vec3(
            (t * 104.).sin() * 0.104,
            (t * 139.).cos() * 0.082,
            -0.48 * (t * 11.).cos(),
        ) * envelope
    }
    pub fn speed(&self) -> f32 {
        self.v
            .reject_from_normalized(if self.air && self.launch_up.is_normalized() {
                self.launch_up
            } else {
                self.road.up()
            })
            .length()
            * 3.6
    }
    fn emit(&mut self, k: Input) {
        let speed = (self.speed() / 280.).min(1.);
        let drive = if k.brake {
            0.
        } else if self.air {
            0.22
        } else if self.boost > 0. {
            1.
        } else if k.gas {
            0.84
        } else if self.speed() < 180. {
            0.72
        } else {
            0.46
        };
        self.thrust += (drive - self.thrust) * DT * 18.;
        let lateral = self.v.dot(self.facing() * Vec3::X);
        let slip = (-lateral / 15. - self.bank * speed * 0.86).clamp(-1., 1.);
        self.slip += (slip - self.slip) * DT * 22.;
        let power = (speed.sqrt() * (0.17 + 0.96 * self.thrust)).min(1.);
        self.trail.push_front(TrailPoint {
            p: self.p,
            rotation: self.rotation(),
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
            self.distance
        }
    }
    pub fn ai(&self, t: &Track) -> Input {
        self.pilot(t, 1.6)
    }
    pub fn pilot(&self, t: &Track, lane: f32) -> Input {
        let s = self.distance;
        let speed = self.v.dot(self.road.forward());
        let look = 7. + speed.max(0.) * 0.20;
        // Set up a pass on the open side before committing to a bend.
        let lane = if let Some(&(_, x)) = t
            .blocks
            .iter()
            .find(|&&(at, x)| x.abs() >= 3. && (-2. ..60.).contains(&(at - s)))
        {
            -x.signum() * 4.1
        } else {
            lane
        };
        let target = self.road.rot.conjugate() * (t.at(s + look).point(lane, 0.) - self.p);
        let angle = target.x.atan2(target.z);
        let error = angle - self.yaw;
        // Look ahead through the braking distance. A vertical loop needs
        // surface adhesion but very little steering.
        let bend = |ahead| {
            let f = t.at(s + ahead);
            f.right().dot(t.at(s + ahead + 12.).forward()).abs()
        };
        let corner = bend(0.).max(bend(18.)).max(bend(36.));
        let weaving = t
            .blocks
            .iter()
            .any(|&(at, x)| x.abs() >= 3. && (0. ..105.).contains(&(at - s)));
        let braking = (corner > 0.21 || weaving) && speed > 62.;
        Input {
            steer: (error.sin() * 6.).clamp(-1., 1.),
            jump: t.gaps.iter().any(|&(a, _)| (0.0..11.0).contains(&(a - s)))
                || t.blocks
                    .iter()
                    .any(|&(a, x)| x.abs() < 3. && (0.0..21.).contains(&(a - s))),
            gas: !weaving && corner < 0.18,
            overdrive: !weaving
                && corner < 0.14
                && bend(58.) < 0.14
                && self.boost == 0.
                && self.charge >= 1.
                && !self.air
                && angle.abs() < 0.14
                && speed > 48.
                && !self.boost_held,
            brake: braking,
        }
    }
    fn step(&mut self, t: &Track, k: Input) {
        if self.wait > 0. {
            self.wait -= DT;
            // Drag keeps the wreck in view below the lip.
            self.v *= 1. - DT * 3.;
            self.v -= Vec3::Y * 36. * DT;
            self.p += self.v * DT;
            self.bank += DT * 3.2;
            self.yaw += DT * 1.4;
            self.thrust = 0.;
            self.trail.pop_back();
            if self.wait < DT * 0.5 {
                let reset = self.reset;
                let falls = self.falls;
                let charge = self.charge;
                let elapsed = self.elapsed;
                *self = Self {
                    chassis: self.chassis,
                    ..Self::new(0.)
                };
                self.place(t, reset, 0.);
                self.elapsed = elapsed;
                self.falls = falls;
                self.charge = charge;
                self.boost_held = k.overdrive;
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
        if k.overdrive
            && !self.boost_held
            && !k.brake
            && !self.air
            && self.boost == 0.
            && self.charge >= 1.
        {
            self.charge -= 1.;
            self.boost = self.chassis.duration;
        }
        self.boost_held = k.overdrive;
        if !self.air && self.boost == 0. && self.v.dot(self.road.forward()) > 35. {
            let aligned = self.v.normalize().dot(self.road.forward()) > 0.984;
            let turning = self.road.forward().dot(t.at(self.distance + 12.).forward()) < 0.9998;
            self.charge = (self.charge + DT * if aligned && turning { 0.63 } else { 0.16 }).min(4.);
        }
        let old = self.p;
        self.wheel = k.steer;
        self.yaw += k.steer * DT * self.chassis.turn_rate;
        self.yaw = self.yaw.sin().atan2(self.yaw.cos());
        let lag = self.yaw - self.camera_yaw;
        self.camera_yaw += lag.sin().atan2(lag.cos()) * DT * 12.;
        self.bank += (-k.steer * 0.55 - self.bank) * DT * 7.;
        if k.jump && !self.held && !self.air {
            self.timed = t
                .gaps
                .iter()
                .any(|&(a, _)| (0.0..8.).contains(&(a - self.distance)));
            self.launch_up = self.road.up();
            self.v += self.launch_up * 12.;
            self.air = true;
        }
        self.held = k.jump;
        if self.air {
            self.v -= self.launch_up * 30. * DT;
        } else {
            self.grip = (self.grip + DT * 4.).min(1.);
            let speed = if k.brake {
                24.
            } else if self.boost > 0. {
                self.chassis.boost_speed()
            } else if k.gas {
                self.chassis.throttle_speed
            } else {
                self.chassis.cruise
            };
            // Accelerate along the current heading. Traction rotates momentum
            // toward the nose without snapping sideways on touchdown.
            let local = self.road.rot.conjugate() * self.v;
            let magnitude = local.x.hypot(local.z);
            let next = magnitude
                + (speed - magnitude).clamp(
                    if k.brake { -84. } else { -46. } * DT,
                    if self.boost > 0. {
                        102.
                    } else {
                        self.chassis.acceleration
                    } * DT,
                );
            let velocity_heading = local.x.atan2(local.z);
            let delta = self.yaw - velocity_heading;
            let heading = if magnitude < 1. {
                self.yaw
            } else {
                velocity_heading
                    + delta.sin().atan2(delta.cos()) * DT * self.chassis.grip * self.grip
            };
            self.v = self.road.rot * vec3(next * heading.sin(), 0., next * heading.cos());
        }
        self.p += self.v * DT;
        self.distance = t.project(self.p, self.distance, 3.);
        let s = self.distance;
        let next = t.at(s);
        // Carry the attitude over changes in surface normal without steering
        // the car through horizontal corners. Airborne momentum stays inertial.
        let transport = Quat::from_rotation_arc(self.road.up(), next.up());
        let relative = next.rot.conjugate() * transport * self.road.rot * Vec3::Z;
        let change = relative.x.atan2(relative.z);
        self.yaw += change;
        self.camera_yaw += change;
        if !self.air {
            self.v = transport * self.v;
        }
        self.road = next;
        let local = next.local(self.p);
        for &(at, offset) in &t.blocks {
            if (s - at).abs() < 2.8 && (local.x - offset).abs() < 5. && local.y < 1.25 {
                self.fall(at + 6.);
                return;
            }
        }
        if self.air && local.y > 15. {
            self.fall(self.safe);
            return;
        }
        if !self.air || local.y <= 0. {
            if let Some(end) = t.gap(s) {
                self.fall(end + 4.);
            } else if s < -6. || local.x.abs() > t.width {
                self.fall(self.safe.max(0.));
            } else {
                if self.air {
                    if self.timed {
                        self.boost = self.chassis.duration;
                    }
                    self.timed = false;
                    self.grip = 0.;
                }
                self.air = false;
                self.p = next.point(local.x, 0.);
                self.v = self.v.reject_from_normalized(next.up());
                self.safe = s;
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
        self.v = self.v * 0.63 - self.road.up() * 3.;
    }
}
pub fn tick(cars: &mut [Car], t: &Track, keys: impl AsRef<[Input]>) {
    let keys = keys.as_ref();
    assert_eq!(cars.len(), keys.len());
    for (car, &input) in cars.iter_mut().zip(keys) {
        if car.finish.is_some() {
            car.trail.pop_back();
            continue;
        }
        let previous = car.distance;
        car.step(t, input);
        if car.distance >= t.end() && car.wait <= 0. {
            let fraction =
                ((t.end() - previous) / (car.distance - previous).max(0.0001)).clamp(0., 1.);
            car.finish = Some(car.elapsed + fraction * DT);
            car.v = Vec3::ZERO;
            car.boost = 0.;
            car.thrust = 0.;
            car.timed = false;
        }
        car.elapsed += DT;
    }
    for i in 1..cars.len() {
        let (before, rest) = cars.split_at_mut(i);
        for a in before {
            collide(a, &mut rest[0]);
        }
    }
}
pub fn standings(cars: &[Car]) -> Vec<usize> {
    let mut order: Vec<_> = (0..cars.len()).collect();
    order.sort_by(|&a, &b| match (cars[a].finish, cars[b].finish) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        _ => cars[b].progress().total_cmp(&cars[a].progress()),
    });
    order
}
fn collide(a: &mut Car, b: &mut Car) {
    if a.finish.is_some() || b.finish.is_some() {
        return;
    }
    if a.wait > 0. || b.wait > 0. {
        return;
    }
    let delta = b.p - a.p;
    if delta.dot(a.road.up()).abs() > 1.3 || delta.dot(b.road.up()).abs() > 1.3 {
        return;
    }
    // Resolve on both cars' oriented axes, including inverted frames.
    let axes = |q: Quat| [q * Vec3::X, q * Vec3::Z];
    let left = axes(a.facing());
    let right = axes(b.facing());
    let mut depth = f32::INFINITY;
    let mut n = Vec3::ZERO;
    for axis in [left, right].into_iter().flatten() {
        let radius =
            |basis: [Vec3; 2]| 1.15 * axis.dot(basis[0]).abs() + 2.05 * axis.dot(basis[1]).abs();
        let separation = delta.dot(axis);
        let overlap = radius(left) + radius(right) - separation.abs();
        if overlap <= 0. {
            return;
        }
        if overlap < depth {
            depth = overlap;
            n = axis * separation.signum();
        }
    }
    let push = n * depth * 0.5;
    a.p -= push;
    b.p += push;
    let impulse = n * ((a.v - b.v).dot(n).max(0.) * 0.8 + 2.);
    a.impact = 0.19;
    b.impact = 0.19;
    a.v -= impulse;
    b.v += impulse;
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn courses() {
        let mut failures = vec![];
        for t in TRACKS.iter() {
            for chassis in &CHASSIS {
                let mut c = Car::new(2.);
                c.chassis = chassis;
                for _ in 0..12000 {
                    let prior = c.falls;
                    c.step(t, c.ai(t));
                    if c.falls != prior {
                        failures.push((
                            t.name.as_str(),
                            chassis.name,
                            c.distance,
                            c.road.local(c.p).x,
                        ));
                    }
                    if c.distance >= t.end() {
                        break;
                    }
                }
                assert!(c.distance >= t.end(), "{} {}", t.name, chassis.name);
            }
        }
        assert!(failures.is_empty(), "{failures:?}");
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
        let t = &TRACKS[0];
        c.place(t, t.gaps[0].0, 0.);
        for _ in 0..193 {
            c.step(&TRACKS[0], Input::default())
        }
        assert_eq!(c.distance, t.gaps[0].1 + 4.);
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
    for t in TRACKS.iter() {
        let mut cars = [Car::new(-2.), Car::new(2.)];
        for _ in 0..14400 {
            let keys = [cars[0].ai(t), cars[1].ai(t)];
            tick(&mut cars, t, keys);
            if cars.iter().any(|c| c.distance >= t.end()) {
                break;
            }
        }
        assert!(cars.iter().any(|c| c.distance >= t.end()), "{}", t.name);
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
        c.place(t, t.gaps[0].0 - 5., 0.);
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
                overdrive: true,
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
        overdrive: true,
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
        overdrive: true,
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
    let z = 166.;
    let slope = t.at(z).forward().x / t.at(z).forward().z;
    let earned = |heading: f32| {
        let mut c = Car::new(0.);
        c.place(t, z, 0.);
        c.charge = 0.;

        c.v = vec3(heading * 60., 0., 60.);
        c.step(t, Input::default());
        c.charge
    };
    assert!(earned(slope) > 3. * earned(0.));
}

#[test]
fn shake_is_a_short_impulse_and_engine_trail_spans_a_second() {
    let mut car = Car::new(0.);
    car.v.z = 60.;
    assert_eq!(car.boost_kick(), Vec3::ZERO);
    car.step(
        &TRACKS[0],
        Input {
            overdrive: true,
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

#[test]
fn release_keeps_heading_and_traction_aligns_velocity() {
    let mut c = Car::new(0.);
    for _ in 0..15 {
        c.step(
            &TRACKS[0],
            Input {
                steer: 1.,
                ..Input::default()
            },
        );
    }
    let heading = c.yaw;
    for _ in 0..100 {
        c.step(&TRACKS[0], Input::default());
    }
    assert!(heading > 0.2 && (heading - c.yaw).abs() < 0.001);
    assert!((heading - c.v.x.atan2(c.v.z)).abs() < 0.001);
}
#[test]
fn four_finish_times_are_locked_and_sorted() {
    let t = &TRACKS[0];
    let mut cars = crate::grid(4, [0; 4]);
    for (c, d) in cars.iter_mut().zip([0.43, 0.13, 3., 6.]) {
        c.place(t, t.end() - d, c.p.x);
        c.v.z = 60.;
    }
    tick(&mut cars, t, [Input::default(); 4]);
    let first = cars[1].finish.unwrap();
    assert!(first < cars[0].finish.unwrap());
    assert!(cars[2].finish.is_none() && cars[3].finish.is_none());
    assert_eq!(standings(&cars), [1, 0, 2, 3]);
    for _ in 0..30 {
        tick(&mut cars, t, [Input::default(); 4]);
    }
    assert_eq!(cars[1].finish, Some(first));
    assert!(cars.iter().all(|c| c.finish.is_some()));
}
#[test]
fn barriers_can_be_jumped_or_avoided() {
    let t = &TRACKS[6];
    for (offset, jump, crash) in [(-4., false, true), (-4., true, false), (4., false, false)] {
        let mut car = Car::new(0.);
        car.place(t, 167., offset);
        car.v.z = 60.;
        for _ in 0..55 {
            car.step(
                t,
                Input {
                    jump,
                    ..Default::default()
                },
            );
        }
        assert_eq!(car.wait > 0., crash);
    }
}
#[test]
fn four_cars_complete_every_track() {
    for t in TRACKS.iter() {
        let mut cars = crate::grid(4, [0; 4]);
        for _ in 0..18000 {
            let inputs = std::array::from_fn::<_, 4, _>(|i| cars[i].ai(t));
            tick(&mut cars, t, inputs);
            if cars.iter().all(|c| c.finish.is_some()) {
                break;
            }
        }
        assert!(cars.iter().all(|c| c.finish.is_some()), "{}", t.name);
    }
}

#[test]
fn inverted_driving_keeps_progress_and_speed() {
    let t = TRACKS.iter().find(|t| t.name == "ORBITAL").unwrap();
    let mut c = Car::new(0.);
    let mut inverted = false;
    let mut backwards = false;
    for _ in 0..6000 {
        let old = c.progress();
        c.step(t, c.ai(t));
        assert!(c.progress() > old && c.progress() - old < 1.);
        if c.road.up().y < -0.98 {
            inverted = true;
            assert!(c.v.z < 0. && c.speed() > 210. && (c.rotation() * Vec3::Y).y < -0.8);
        }
        if c.v.z < -35. {
            backwards = true;
        }
        if c.progress() >= t.end() {
            break;
        }
    }
    assert!(inverted && backwards && c.progress() >= t.end() && c.falls == 0);
}

#[test]
fn airborne_steering_does_not_redirect_a_jump_on_an_incline() {
    let t = TRACKS.iter().find(|t| t.name == "ORBITAL").unwrap();
    let mut cars = [Car::new(0.), Car::new(0.)];
    for c in &mut cars {
        c.place(t, 792., 0.);
        assert!(c.road.forward().y > 0.1);
        c.v = c.road.forward() * 60.;
    }
    for _ in 0..40 {
        for (id, c) in cars.iter_mut().enumerate() {
            c.step(
                t,
                Input {
                    jump: true,
                    steer: if id == 0 { 1. } else { -1. },
                    ..Input::default()
                },
            );
        }
        assert!(cars[0].air && cars[1].air);
        assert_eq!(cars[0].p, cars[1].p);
        assert_eq!(cars[0].v, cars[1].v);
    }
    assert!((cars[0].yaw - cars[1].yaw).abs() > 1.);
}

#[test]
fn afterburn_takeoff_windows_at_cruise() {
    let t = TRACKS.iter().find(|t| t.name == "AFTERBURN").unwrap();
    for &(start, end) in &t.gaps {
        // Sweep the input by one physics tick at a time on the centreline.
        let mut cleared = 0;
        for ticks in 1..=60 {
            let mut car = Car::new(0.);
            car.place(t, start - ticks as f32 * DT * FASTBACK.cruise, 0.);
            car.v = car.road.forward() * FASTBACK.cruise;
            for i in 0..100 {
                car.step(
                    t,
                    Input {
                        jump: i == 0,
                        ..Default::default()
                    },
                );
                if !car.air || car.wait > 0. {
                    break;
                }
            }
            if car.distance >= end && !car.air && car.wait == 0. {
                cleared += 1;
            }
        }
        let window = cleared as f32 * DT;
        assert!(
            (0.20..=0.301).contains(&window),
            "gap at {start}: {window}s"
        );
    }
}

#[test]
fn barricade_slaloms_require_subsecond_choices_at_full_throttle() {
    let t = TRACKS.iter().find(|t| t.name == "BARRICADE").unwrap();
    let mut obstacles: Vec<_> = t.gaps.iter().chain(&t.blocks).map(|&(s, _)| s).collect();
    obstacles.sort_by(f32::total_cmp);
    let mut pairs = 0;
    for pair in obstacles.windows(2) {
        let spacing = pair[1] - pair[0];
        if spacing < FASTBACK.throttle_speed {
            pairs += 1;
        }
    }
    assert!(pairs >= 11);
}

#[test]
fn selected_chassis_controls_speed_and_overdrive_through_respawn() {
    let t = &TRACKS[0];
    for (model, chassis) in CHASSIS.iter().enumerate() {
        let mut cars = crate::grid(1, [model, 0, 0, 0]);
        let c = &mut cars[0];
        let gas = Input {
            gas: true,
            ..Input::default()
        };
        for _ in 0..160 {
            c.step(t, Input::default());
        }
        assert!((c.speed() / 3.6 - chassis.cruise).abs() < 0.01);
        for _ in 0..66 {
            c.step(t, gas);
        }
        assert!((c.speed() / 3.6 - chassis.throttle_speed).abs() < 0.01);
        assert_eq!(c.charge, 4.);
        c.step(
            t,
            Input {
                overdrive: true,
                ..gas
            },
        );
        assert_eq!(c.boost, chassis.duration);
        for _ in 0..40 {
            c.step(t, gas);
        }
        assert!((c.speed() / 3.6 - chassis.throttle_speed * chassis.multiplier).abs() < 0.01);
        c.place(t, 0., 0.);
        for _ in 0..120 {
            c.step(t, Input { brake: true, ..gas });
        }
        assert!((c.speed() / 3.6 - 24.).abs() < 0.01);
        assert_eq!(c.boost, 0.);
        c.fall(10.);
        for _ in 0..200 {
            c.step(t, Input::default());
        }
        assert_eq!(c.chassis.name, chassis.name);
    }
}

#[test]
fn tight_courses_reward_lifting_off() {
    for t in TRACKS
        .iter()
        .filter(|t| matches!(t.name.as_str(), "KNIFE EDGE" | "SWITCHBACK"))
    {
        let mut c = Car::new(2.);
        for _ in 0..6000 {
            let mut k = c.ai(t);
            k.gas = true;
            k.overdrive = c.boost == 0.;
            k.brake = false;
            c.step(t, k);
            if c.distance >= t.end() || c.wait > 0. {
                break;
            }
        }
        assert!(c.falls > 0, "{} was cleared at continuous throttle", t.name);
    }
}
