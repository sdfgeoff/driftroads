use crate::track::{Motion, BLADE};
use glam::{vec3, Vec3};
use std::collections::VecDeque;
pub const RECOVERY: f32 = 1.6;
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
    // Closed exterior bounds in metres, half-width, tail reach, nose reach.
    pub(crate) footprint: [f32; 3],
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
    footprint: [1.31, 2.50, 2.50],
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
        footprint: [1.22, 2.31, 3.425],
        throttle_speed: 83.,
        grip: 7.5,
        multiplier: 1.18,
        duration: 1.45,
        ..FASTBACK
    },
    Chassis {
        name: "Crossfire",
        footprint: [1.23, 2.79, 2.53],
        throttle_speed: 72.,
        grip: 14.,
        multiplier: 1.38,
        duration: 0.95,
        ..FASTBACK
    },
    Chassis {
        name: "Revenant",
        footprint: [1.27, 2.56, 2.62],
        throttle_speed: 80.,
        grip: 9.,
        multiplier: 1.24,
        duration: 1.05,
        ..FASTBACK
    },
    Chassis {
        name: "Sundowner",
        footprint: [1.20, 2.60, 2.53],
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

// The race clock ends at the gate. Only the presentation continues beyond it.
pub const COAST: f32 = 2.5;
pub const RESULTS_DELAY: f32 = COAST + 0.35;
const PARK: f32 = 92.;
#[derive(Default)]
struct Runout {
    time: f32,
    lane: f32,
    start: Vec3,
    velocity: Vec3,
}

#[derive(Default)]
pub struct Car {
    runout: Runout,
    pub chassis: &'static Chassis,
    pub p: Vec3,
    pub v: Vec3,
    pub yaw: f32,
    spin: f32,
    skid: f32,
    pub road: Frame,
    pub distance: f32,
    launch_up: Vec3,
    pub wheel: f32,
    pub camera_yaw: f32,
    pub finish: Option<f32>,
    pub elapsed: f32,
    pub bank: f32,
    pitch: f32,
    tumble: Vec3,
    pub wait: f32,
    pub exploded: bool,
    pub overdrive: f32,
    pub strip_boost: f32,
    last_strip: Option<usize>,
    pub charge: f32,
    pub flap: f32,
    pub braking: bool,
    boost_held: bool,
    pub impact: f32,
    pub air: bool,
    pub trail: VecDeque<TrailPoint>,
    pub thrust: f32,
    pub drive_accel: f32,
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
        self.facing() * Quat::from_rotation_x(self.pitch) * Quat::from_rotation_z(self.bank)
    }
    pub fn height(&self) -> f32 {
        self.road.local(self.p).y
    }
    pub fn boosting(&self) -> bool {
        self.overdrive > 0. || self.strip_boost > 0.
    }
    pub fn stacked(&self) -> bool {
        self.overdrive > 0. && self.strip_boost > 0.
    }
    pub fn boost_kick(&self) -> Vec3 {
        if !self.boosting() {
            return Vec3::ZERO;
        }
        let t = self.chassis.duration - self.overdrive.max(self.strip_boost);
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
        } else if self.boosting() {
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
            boost: self.boosting(),
            flap: self.flap,
        });
        self.trail.truncate(164);
    }
    pub fn finish_age(&self) -> f32 {
        self.runout.time
    }
    fn coast(&mut self, t: &Track) {
        if self.runout.time >= RESULTS_DELAY {
            return;
        }
        self.runout.time += DT;
        if self.runout.time >= COAST {
            self.distance = t.end() + PARK;
            self.road = t.at(self.distance);
            self.p = self.road.point(self.runout.lane, 0.);
            self.v = Vec3::ZERO;
            self.yaw = 0.;
            self.camera_yaw = 0.;
            self.braking = false;
            self.flap *= 1. - DT * 12.;
            self.thrust = 0.;
            if self.runout.time >= RESULTS_DELAY {
                self.trail.clear();
            }
            return;
        }
        // Hermite glide from the crossing velocity to a stationary lane.
        // Settle sideways drift sooner so a slide cannot carry us off the apron.
        let u = (self.runout.time / COAST).min(1.);
        let ease = u * u * (3. - 2. * u);
        let v = self.runout.velocity;
        let start = self.runout.start;
        let z = start.z + (PARK - start.z) * ease + v.z * COAST * u * (1. - u).powi(2);
        let lateral = (self.runout.time / 1.5).min(1.);
        let x = start.x
            + (self.runout.lane - start.x) * lateral * lateral * (3. - 2. * lateral)
            + v.x * self.runout.time * (1. - self.runout.time / 0.4).max(0.).powi(2);
        self.distance = t.end() + z;
        self.road = t.at(self.distance);
        let mut height = 0.;
        if self.air {
            let time = self.runout.time;
            height = (start.y + time * (v.y - 15. * time)).max(0.);
            self.air = height > 0.;
        }
        let p = self.road.point(x, height);
        self.v = (p - self.p) / DT;
        self.p = p;
        self.wheel *= 1. - DT * 10.;
        self.bank *= 1. - DT * 6.;
        self.pitch *= 1. - DT * 6.;
        self.yaw *= 1. - DT * 6.;
        self.camera_yaw *= 1. - DT * 5.;
        self.impact = (self.impact - DT).max(0.);
        self.overdrive = (self.overdrive - DT).clamp(0., (0.32 - self.runout.time).max(0.));
        self.strip_boost = (self.strip_boost - DT).clamp(0., (0.32 - self.runout.time).max(0.));
        self.braking = !self.air && self.runout.time > 0.32;
        self.flap += (self.braking as u8 as f32 - self.flap) * DT * 10.;
        self.emit(Input {
            brake: self.braking,
            ..Input::default()
        });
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
        // Take a nearby strip on our side, but give obstacle avoidance priority.
        let strip = t
            .strips
            .iter()
            .find(|pad| (0. ..58.).contains(&(pad.at - s)) && (pad.offset - lane).abs() < 3.);
        let lane = strip.map_or(lane, |pad| pad.offset);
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
        let moving = t
            .hazards
            .iter()
            .find(|h| (-5. ..105.).contains(&(h.at - s)));
        let lane = if let Some(h) = moving.filter(|h| h.at - s < 68.) {
            if let Motion::Rotor { offset } = h.motion {
                -offset.signum() * 5.6
            } else {
                let arrival = self.elapsed + (h.at - s) / speed.max(48.);
                let x = h.pose(arrival).0;
                if x.abs() < 1. && h.at - s < 35. {
                    self.road.local(self.p).x.signum() * 6.
                } else {
                    -x.signum() * 6.
                }
            }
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
        let weaving = moving.is_some()
            || t.blocks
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
            overdrive: strip.is_none()
                && !weaving
                && corner < 0.14
                && bend(58.) < 0.14
                && self.overdrive == 0.
                && self.charge >= 1.
                && !self.air
                && angle.abs() < 0.14
                && speed > 48.
                && !self.boost_held,
            brake: braking,
        }
    }
    // Clip the footprint to the road's side edges before testing the two
    // lips of a gap. A corner past the side cannot support a diagonal landing.
    fn supported(&self, t: &Track, x: f32) -> bool {
        let s = self.distance;
        if x.abs() <= t.width && s >= -6. && t.gap(s).is_none() {
            return true;
        }
        let [half_width, tail, nose] = self.chassis.footprint;
        let (sin, cos) = self.yaw.sin_cos();
        let point = |u: f32, v: f32| (x + cos * u + sin * v, s - sin * u + cos * v);
        let mut a = point(-half_width, -tail);
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        let mut include = |z: f32| {
            lo = lo.min(z);
            hi = hi.max(z);
        };
        for b in [
            point(half_width, -tail),
            point(half_width, nose),
            point(-half_width, nose),
            a,
        ] {
            if b.0.abs() <= t.width {
                include(b.1);
            }
            for edge in [-t.width, t.width] {
                if (a.0 < edge) != (b.0 < edge) {
                    include(a.1 + (b.1 - a.1) * ((edge - a.0) / (b.0 - a.0)));
                }
            }
            a = b;
        }
        lo = lo.max(-6.);
        hi >= lo && !t.gaps.iter().any(|&(start, end)| lo > start && hi < end)
    }

    fn restart_distance(&self, t: &Track, mut s: f32) -> f32 {
        // Reserve the normal 11 m launch window after reaching cruise from rest.
        // A landing can itself be a short platform. Check the next gap too.
        let runway = self.chassis.cruise.powi(2) / (2. * self.chassis.acceleration) + 11.;
        for &(start, end) in &t.gaps {
            if s < end + 4. && start - s < runway {
                s = end + 4.;
            }
        }
        // A moving obstacle could sweep across a stationary respawn.
        for h in &t.hazards {
            if (-6. ..24.).contains(&(h.at - s)) {
                s = h.at + 6.;
            }
        }
        s
    }

    fn step(&mut self, t: &Track, k: Input) {
        self.drive_accel = 0.;
        self.elapsed += DT;
        if self.wait > 0. {
            self.wait -= DT;
            if !self.exploded {
                // Drag keeps the wreck in view below the lip.
                self.v *= 1. - DT * 3.;
                self.v -= Vec3::Y * 36. * DT;
                self.p += self.v * DT;
                self.pitch += DT * self.tumble.x;
                self.yaw += DT * self.tumble.y;
                self.bank += DT * self.tumble.z;
                self.thrust = 0.;
                self.trail.pop_back();
            }
            if self.wait < DT * 0.5 {
                let reset = self.reset;
                let falls = self.falls;
                let charge = self.charge;
                let elapsed = self.elapsed;
                *self = Self {
                    chassis: self.chassis,
                    ..Self::new(0.)
                };
                self.place(t, self.restart_distance(t, reset), 0.);
                self.elapsed = elapsed;
                self.falls = falls;
                self.charge = charge;
                self.boost_held = k.overdrive;
                self.held = k.jump;
            }
            return;
        }
        self.impact = (self.impact - DT).max(0.);
        self.overdrive = (self.overdrive - DT).max(0.);
        self.strip_boost = (self.strip_boost - DT).max(0.);
        self.braking = k.brake && !self.air;
        self.flap += (if self.braking { 1. } else { 0. } - self.flap) * DT * 13.;
        if self.braking {
            self.overdrive = 0.;
            self.strip_boost = 0.;
        }
        // Latch entry even when braking or airborne. Landing or releasing
        // the brake halfway along a strip must not trigger a second burst.
        let x = self.road.local(self.p).x;
        if let Some(index) = t
            .strips
            .iter()
            .position(|pad| pad.contains(self.distance, x))
        {
            if self.last_strip != Some(index) {
                self.last_strip = Some(index);
                if !self.air && !k.brake && self.v.dot(self.road.forward()) > 0. {
                    self.strip_boost = self.chassis.duration;
                }
            }
        }
        if k.overdrive
            && !self.boost_held
            && !k.brake
            && !self.air
            && self.overdrive == 0.
            && self.charge >= 1.
        {
            self.charge -= 1.;
            self.overdrive = self.chassis.duration;
        }
        self.boost_held = k.overdrive;
        if !self.air && !self.boosting() && self.v.dot(self.road.forward()) > 35. {
            let aligned = self.v.normalize().dot(self.road.forward()) > 0.984;
            let turning = self.road.forward().dot(t.at(self.distance + 12.).forward()) < 0.9998;
            self.charge = (self.charge + DT * if aligned && turning { 0.63 } else { 0.16 }).min(4.);
        }
        let old = self.p;
        self.wheel = k.steer;
        self.yaw += (k.steer * self.chassis.turn_rate + self.spin) * DT;
        // Angular drag from the hover stabilizers.
        self.spin *= 1. - DT * (3. + 0.25 * self.chassis.grip);
        self.yaw = self.yaw.sin().atan2(self.yaw.cos());
        let lag = self.yaw - self.camera_yaw;
        self.camera_yaw += lag.sin().atan2(lag.cos()) * DT * 12.;
        self.bank += (-k.steer * 0.55 - self.bank) * DT * 7.;
        if k.jump && !self.held && !self.air {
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
            } else if self.boosting() {
                self.chassis.boost_speed() * if self.stacked() { 1.2 } else { 1. }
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
                    if self.boosting() {
                        102.
                    } else {
                        self.chassis.acceleration
                    } * DT,
                );
            self.drive_accel = ((next - magnitude) / DT).max(0.);
            let velocity_heading = local.x.atan2(local.z);
            let delta = self.yaw - velocity_heading;
            // With the pads sliding, align the body to the velocity before
            // regaining lateral traction. Airborne cars retain their momentum.
            let slip_angle = delta.sin().atan2(delta.cos());
            self.yaw -= slip_angle * self.skid * DT * self.chassis.grip * 0.46;
            self.skid *= 1. - DT * (if k.brake { 6. } else { 3. });
            let heading = if magnitude < 1. {
                self.yaw
            } else {
                velocity_heading
                    + slip_angle * DT * self.chassis.grip * self.grip * (1. - self.skid)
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
        let barrier = t.blocks.iter().find(|&&(at, offset)| {
            (s - at).abs() < 2.8 && (local.x - offset).abs() < 5. && local.y < 1.25
        });
        let moving = t.hazards.iter().find(|h| {
            if (s - h.at).abs() > 7. {
                return false;
            }
            let road = t.at(h.at);
            let [w, tail, nose] = self.chassis.footprint;
            match h.motion {
                Motion::Pendulum => {
                    let (x, y) = h.pose(self.elapsed);
                    let point = self.facing().conjugate() * (road.point(x, y) - self.p);
                    let near = point.clamp(vec3(-w, 0.35, -tail), vec3(w, 1.55, nose));
                    point.distance_squared(near) < crate::track::BALL_RADIUS.powi(2)
                }
                Motion::Rotor { offset } => {
                    let rot = self.facing();
                    let center = self.p + rot * vec3(0., 0.95, (nose - tail) * 0.5);
                    let half = vec3(w, 0.60, (nose + tail) * 0.5);
                    h.blades(road, self.elapsed, offset)
                        .iter()
                        .any(|blade| boxes_overlap(Frame { p: center, rot }, half, *blade, BLADE))
                }
            }
        });
        if let Some(at) = barrier.map(|b| b.0).or_else(|| moving.map(|h| h.at)) {
            self.recover(at + 6.);
            self.exploded = true;
            self.v = Vec3::ZERO;
            self.thrust = 0.;
            self.trail.clear();
            return;
        }
        if self.air && local.y > 15. {
            self.fall(self.safe, 0.);
            return;
        }
        if !self.air || local.y <= 0. {
            if !self.supported(t, local.x) {
                let gap = t.gap(s);
                let side = if local.x.abs() > t.width {
                    local.x.signum()
                } else {
                    0.
                };
                self.fall(gap.map_or(self.safe.max(0.), |end| end + 4.), side);
            } else {
                if self.air {
                    self.grip = 0.;
                }
                self.air = false;
                self.p = next.point(local.x, 0.);
                self.v = self.v.reject_from_normalized(next.up());
                if t.gap(s).is_none() {
                    self.safe = s;
                }
            }
        }
        if self.wait == 0. && self.p != old {
            self.emit(k);
        }
    }
    fn fall(&mut self, reset: f32, side: f32) {
        // Tip toward the unsupported edge. Vary each tumble reproducibly,
        // without consuming shared random state across players or views.
        let phase = self.distance * 0.37 + self.falls as f32 * 2.4 + self.wheel;
        let v = self.road.rot.conjugate() * self.v;
        let speed = (v.length() / 80.).min(1.);
        let (a, b) = phase.sin_cos();
        let roll = if side == 0. {
            2.6 * a
        } else {
            -side * (2.9 + speed + 0.7 * b)
        };
        let pitch = if side == 0. {
            v.z.signum() * (2.4 + speed + 1.3 * b)
        } else {
            1.8 * a
        };
        self.tumble = vec3(pitch, self.wheel * 1.8 + 1.6 * b + v.x * 0.02, roll);
        self.recover(reset);
        self.v = self.v * 0.63 - self.road.up() * 3.;
    }
    fn recover(&mut self, reset: f32) {
        self.wait = RECOVERY;
        self.reset = reset;
        self.falls += 1;
        self.air = true;
        self.overdrive = 0.;
        self.strip_boost = 0.;
    }
}
pub fn results_ready(cars: &[Car]) -> bool {
    cars.iter()
        .all(|c| c.finish.is_some() && c.finish_age() >= RESULTS_DELAY)
}

fn begin_runout(cars: &mut [Car], id: usize, t: &Track) {
    let gate = t.at(t.end());
    let start = gate.local(cars[id].p);
    let lane = (0..cars.len())
        .map(|i| (i as f32 - (cars.len() - 1) as f32 * 0.5) * 3.6)
        .filter(|&x| {
            cars.iter()
                .enumerate()
                .all(|(j, other)| j == id || other.finish.is_none() || other.runout.lane != x)
        })
        .min_by(|a, b| (a - start.x).abs().total_cmp(&(b - start.x).abs()))
        .unwrap();
    let velocity = gate.rot.conjugate() * cars[id].v;
    cars[id].runout = Runout {
        start,
        velocity,
        lane,
        time: 0.,
    };
}

pub fn tick(cars: &mut [Car], t: &Track, keys: impl AsRef<[Input]>) {
    let keys = keys.as_ref();
    assert_eq!(cars.len(), keys.len());
    for (id, &input) in keys.iter().enumerate() {
        let car = &mut cars[id];
        if car.finish.is_some() {
            car.elapsed += DT;
            car.coast(t);
            continue;
        }
        let previous = car.distance;
        let start_time = car.elapsed;
        let recovering = car.wait > 0.;
        car.step(t, input);
        if car.distance >= t.end() && car.wait <= 0. {
            let fraction =
                ((t.end() - previous) / (car.distance - previous).max(0.0001)).clamp(0., 1.);
            car.finish = Some(start_time + fraction * DT);
            begin_runout(cars, id, t);
            continue;
        }
        if recovering && car.wait == 0. {
            // Leave space for another driver on the landing, including one
            // arriving at speed or recovering on this same tick.
            let frame = car.road;
            let clear = |x: &f32| {
                cars.iter().enumerate().all(|(j, other)| {
                    let p = frame.local(other.p);
                    id == j
                        || other.wait > 0.
                        || other.finish.is_some()
                        || p.z > 7.
                        || p.z < -7. - other.v.dot(frame.forward()).max(0.) * 0.2
                        || (p.x - x).abs() >= 2.7
                })
            };
            if let Some(x) = [0_f32, -2.8, 2.8, -5.6, 5.6]
                .into_iter()
                .filter(|x| x.abs() + cars[id].chassis.footprint[0] <= t.width)
                .find(clear)
            {
                cars[id].p = frame.point(x, 0.);
            }
        }
    }
    // Revisit neighbours displaced by the next pair in a pile-up.
    for _ in 0..3 {
        let mut contact = false;
        for i in 1..cars.len() {
            let (before, rest) = cars.split_at_mut(i);
            for a in before {
                contact |= collide(a, &mut rest[0], t);
            }
        }
        if !contact {
            break;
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

// Separating axes for a yawed chassis and a blade rotating in the road cross-section.
fn boxes_overlap(a: Frame, ha: Vec3, b: Frame, hb: Vec3) -> bool {
    let axes = [a.right(), a.up(), a.forward()];
    let other = [b.right(), b.up(), b.forward()];
    let delta = b.p - a.p;
    let overlap = |axis: Vec3| {
        let extent = |frame: Frame, h: Vec3| (frame.rot.conjugate() * axis).abs().dot(h);
        delta.dot(axis).abs() <= extent(a, ha) + extent(b, hb)
    };
    axes.into_iter().chain(other).all(overlap)
        && axes
            .iter()
            .all(|a| other.iter().all(|b| overlap(a.cross(*b))))
}

// Equal-mass rigid bodies in the local road plane. The centre of the
// collision hull can be ahead of the vehicle origin on a long nose.
struct Hull {
    center: Vec3,
    axes: [Vec3; 2],
    half: [f32; 2],
}
impl Hull {
    fn new(car: &Car, up: Vec3) -> Self {
        let [width, tail, nose] = car.chassis.footprint;
        let forward = (car.facing() * Vec3::Z)
            .reject_from_normalized(up)
            .normalize();
        Self {
            center: car.p + forward * ((nose - tail) * 0.5),
            axes: [up.cross(forward), forward],
            half: [width, (nose + tail) * 0.5],
        }
    }
    // A disk trimmed to the two flanks. The front and rear arcs meet
    // the straight sides at these four corners, preserving overall length.
    fn corners(&self) -> [Vec3; 4] {
        let x = self.axes[0] * self.half[0];
        let z = self.axes[1] * (self.half[1].powi(2) - self.half[0].powi(2)).sqrt();
        [x + z, x - z, -x + z, -x - z]
    }
    fn support(&self, n: Vec3) -> Vec3 {
        let [w, r] = self.half;
        let x = n.dot(self.axes[0]) * r;
        if x.abs() <= w {
            return n * r;
        }
        self.axes[0] * (w * x.signum())
            + self.axes[1] * (n.dot(self.axes[1]).signum() * (r * r - w * w).sqrt())
    }
    // Tangent interval of the supporting feature. Only a flat flank
    // has a nonzero span. Use the midpoint when two flanks meet.
    fn span(&self, n: Vec3, tangent: Vec3) -> (f32, f32) {
        if n.dot(self.axes[1]).abs() < 1e-5 {
            let z = (self.half[1].powi(2) - self.half[0].powi(2)).sqrt();
            (-z, z)
        } else {
            let p = self.support(n).dot(tangent);
            (p, p)
        }
    }
    fn inverse_inertia(&self) -> f32 {
        3. / (self.half[0].powi(2) + self.half[1].powi(2))
    }
}

fn collide(a: &mut Car, b: &mut Car, t: &Track) -> bool {
    if a.finish.is_some() || b.finish.is_some() || a.wait > 0. || b.wait > 0. {
        return false;
    }
    let delta = b.p - a.p;
    let (ua, ub) = (a.road.up(), b.road.up());
    if delta.length_squared() > 64.
        || delta.dot(ua).abs() > 1.3
        || delta.dot(ub).abs() > 1.3
        || ua.dot(ub) < 0.5
    {
        return false;
    }
    let up = (ua + ub).normalize();
    let (left, right) = (Hull::new(a, up), Hull::new(b, up));
    let offset = (right.center - left.center).reject_from_normalized(up);
    let mut depth = f32::INFINITY;
    let mut n = Vec3::ZERO;
    // Separating axes for side/side, arc/arc and corner/arc contacts.
    let axes = [left.axes[0], right.axes[0], offset]
        .into_iter()
        .chain(left.corners().map(|p| offset - p))
        .chain(right.corners().map(|p| offset + p));
    for direction in axes {
        let Some(axis) = direction.try_normalize() else {
            continue;
        };
        let separation = offset.dot(axis);
        let overlap = (left.support(axis) + right.support(axis)).dot(axis) - separation.abs();
        if overlap <= 0.0001 {
            return false;
        }
        if overlap < depth {
            depth = overlap;
            n = axis * separation.signum();
        }
    }
    let tangent = n.cross(up);
    let d = offset.dot(tangent);
    let (l0, l1) = left.span(n, tangent);
    let (r0, r1) = right.span(-n, tangent);
    let arm_a = 0.5 * (l0.max(d + r0) + l1.min(d + r1));
    let arm_b = arm_a - d;
    let closing = (a.v - b.v).dot(n) + a.spin * arm_a - b.spin * arm_b;
    if closing > 0. {
        let (ia, ib) = (left.inverse_inertia(), right.inverse_inertia());
        let impulse = 1.18 * closing / (2. + ia * arm_a * arm_a + ib * arm_b * arm_b);
        a.v -= n * impulse;
        b.v += n * impulse;
        a.spin -= impulse * arm_a * ia;
        b.spin += impulse * arm_b * ib;
        for car in [&mut *a, &mut *b] {
            let lateral = impulse * n.dot(car.facing() * Vec3::X).abs();
            car.skid = car.skid.max((lateral / 6. + car.spin.abs() / 4.).min(1.));
        }
        if closing > 1. {
            let kick = (closing * 0.02).min(0.19);
            a.impact = a.impact.max(kick);
            b.impact = b.impact.max(kick);
        }
    }
    // Separate even resting cars without adding energy or replaying impact FX.
    for (car, sign) in [(a, -1.), (b, 1.)] {
        car.p += n * (sign * depth * 0.5);
        car.distance = t.project(car.p, car.distance, 4.);
        car.road = t.at(car.distance);
        if !car.air {
            car.p = car.road.point(car.road.local(car.p).x, 0.);
            car.v = car.v.reject_from_normalized(car.road.up());
        }
    }
    true
}

#[cfg(test)]
mod tests;
