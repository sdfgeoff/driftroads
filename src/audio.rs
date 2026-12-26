//! Continuous engine voices and single-bounce deck reflections.
//! Geometry is sampled on the game thread. The callback only interpolates
//! controls, synthesizes the voices and reads the preallocated delays.
use crate::race::{Car, Track};
use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};
use std::f32::consts::TAU;

#[derive(Default)]
struct Smooth {
    value: f32,
    target: f32,
}
impl Smooth {
    fn step(&mut self, k: f32) -> f32 {
        self.value += k * (self.target - self.value);
        if self.value.abs() < 1e-12 {
            self.value = 0.;
        }
        self.value
    }
}

#[derive(Default)]
struct Voice {
    speed: Smooth,
    load: Smooth,
    burner: Smooth,
    deck: Smooth,
    gain: Smooth,
    shaft: f32,
    turbine: f32,
    strip_phase: f32,
    noise: u32,
    low: f32,
    mid: f32,
    air_noise: f32,
    air: bool,
    hit: bool,
    exploded: bool,
    strip: bool,
    running: bool,
    jump: f32,
    surge: f32,
    thud: f32,
    blast: f32,
    crack: f32,
    boom_phase: f32,
    debris: f32,
    falls: u32,
}
impl Voice {
    fn update(&mut self, c: &Car, road: bool, active: bool) {
        let running = active && c.wait <= 0. && c.finish_age() < crate::race::COAST;
        let speed = c.speed() / 3.6;
        self.gain.target = running as u8 as f32;
        self.speed.target = (speed / 100.).min(1.6);
        // Positive longitudinal acceleration measures applied force per mass.
        // Estimate the holding effort at steady speed from drag.
        self.load.target = if running && !c.air && !c.braking && c.finish.is_none() {
            (c.drive_accel / 75. + 0.32 * self.speed.target.powi(2)).min(1.)
        } else {
            0.
        };
        self.deck.target = (road && !c.air && running) as u8 as f32;
        self.burner.target = if !running || !c.boosting() {
            0.
        } else if c.stacked() {
            1.3
        } else {
            1.
        };
        if running && self.running {
            if c.jumped && !self.air {
                self.jump = 1.;
            }
            if c.strip_boost > 0. && !self.strip {
                self.surge = 1.;
            }
            if (!c.air && self.air && c.falls == self.falls) || (c.impact > 0. && !self.hit) {
                self.thud = 1.;
            }
        }
        if active && c.exploded && !self.exploded {
            self.blast = 1.;
            self.crack = 1.;
            self.debris = 1.;
            self.boom_phase = 0.;
        }
        self.falls = c.falls;
        self.running = running;
        self.air = c.air;
        self.strip = c.strip_boost > 0.;
        self.hit = c.impact > 0.;
        self.exploded = c.exploded;
    }

    // Return the exterior sound and the listener's own wind separately.
    fn sample(&mut self, dt: f32) -> (f32, f32) {
        let speed = self.speed.step(95. * dt);
        let load = self.load.step(42. * dt);
        let burner = self.burner.step(33. * dt);
        let deck = self.deck.step(150. * dt);
        let gain = self.gain.step(95. * dt);
        self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
        let white = self.noise as i32 as f32 / 2147483648.;
        self.low += (white - self.low) * 0.016;
        self.mid += (white - self.mid) * 0.12;
        self.air_noise += (white - self.air_noise) * (0.14 + 0.25 * speed);
        let hiss = self.air_noise - self.mid;
        let rumble = self.mid - self.low;

        self.shaft = (self.shaft + dt * (42. + 116. * speed)).fract();
        self.turbine =
            (self.turbine + dt * (205. + 275. * speed + 135. * load + 210. * burner)).fract();
        let p = TAU * self.shaft;
        let q = TAU * self.turbine;
        let motor = (0.048 + 0.025 * speed) * p.sin() + 0.022 * (2. * p).sin();
        let drive =
            load * (0.044 * (3. * p + 0.55 * q.sin()).sin() + 0.025 * q.sin() + 0.13 * rumble);
        let jet = burner * (0.38 * rumble + 0.20 * hiss + 0.027 * (q + 0.6 * p.sin()).sin());
        let road = deck * speed * (0.59 * self.low + 0.13 * rumble);
        let wind = speed * speed * (0.21 * self.air_noise + 0.38 * self.low);

        // The pads push against the deck briefly. Let the pressure fall
        // away faster than the wash of air, using the existing noise bands.
        let pressure = self.jump * self.jump;
        let attack = (1. - self.jump) * 24.;
        let lift = attack.min(1.)
            * (pressure * (1.32 * self.low + 0.19 * rumble)
                + self.jump * (0.12 + 0.15 * speed) * hiss);
        self.strip_phase = (self.strip_phase + dt * (350. + 1000. * self.surge)).fract();
        let strip = self.surge * (0.078 * (TAU * self.strip_phase).sin() + 0.2 * rumble);
        let impact = self.thud * (0.44 * rumble + 0.24 * (self.thud * 65.).sin());
        // A sharp transient, a falling pressure pulse and a longer noisy tail.
        let mut blast = 0.;
        if self.debris > 0. {
            self.boom_phase = (self.boom_phase + dt * (41. + 104. * self.blast.powi(3))).fract();
            let phase = TAU * self.boom_phase;
            blast = self.crack * (white * 0.65 + rumble * 1.4)
                + self.blast * (0.51 * phase.sin() + 0.19 * (phase * 2.04).sin() + 1.2 * rumble)
                + self.debris * (2.2 * self.low + 0.14 * hiss);
        }
        self.crack *= 1. - dt * 39.;
        self.debris *= 1. - dt * 3.7;
        self.jump *= 1. - dt * 9.;
        self.surge *= 1. - dt * 9.;
        self.thud *= 1. - dt * 19.;
        self.blast *= 1. - dt * 5.2;
        // Don't spend callback time on subnormal envelope tails.
        for v in [
            &mut self.crack,
            &mut self.debris,
            &mut self.blast,
            &mut self.jump,
            &mut self.surge,
            &mut self.thud,
        ] {
            if *v < 1e-6 {
                *v = 0.;
            }
        }
        (
            gain * (motor + drive + jet + road + lift + strip + impact) + blast,
            gain * wind,
        )
    }
}

fn seat(id: usize, n: usize) -> f32 {
    match (n, id) {
        (1, _) | (3, 2) => 0.,
        (_, 0 | 2) => -0.48,
        _ => 0.48,
    }
}
fn add(out: &mut [f32; 2], value: f32, pan: f32) {
    out[0] += value * (1. - pan);
    out[1] += value * (1. + pan);
}

// A direct path and a reflected path share one delay line per emitter.
// Changing propagation distance provides Doppler shift for nearby passes.
#[derive(Default)]
struct Path {
    gain: Smooth,
    pan: Smooth,
    delay: Smooth,
}
impl Path {
    fn set(&mut self, gain: f32, pan: f32, samples: f32) {
        if self.gain.value < 0.0001 {
            self.delay.value = samples;
            self.pan.value = pan;
        }
        self.gain.target = gain;
        self.delay.target = samples;
        self.pan.target = pan;
    }
    fn render(&mut self, out: &mut [f32; 2], buf: &[f32], head: usize, dt: f32) {
        let gain = self.gain.step(110. * dt);
        if gain < 0.0001 {
            return;
        }
        let delay = self.delay.step(48. * dt);
        let i = (head + buf.len() - delay as usize) % buf.len();
        let j = if i == 0 { buf.len() - 1 } else { i - 1 };
        add(
            out,
            gain * (buf[i] + delay.fract() * (buf[j] - buf[i])),
            self.pan.step(70. * dt),
        );
    }
}
struct Source {
    voice: Voice,
    direct: Path,
    echoes: [Path; 4],
    dry: Vec<f32>,
    filtered: Vec<f32>,
    low: f32,
}
impl Source {
    fn paths(&mut self, c: &Car, id: usize, listeners: &[Car], t: &Track, rate: f32) {
        let n = listeners.len();
        if id < n {
            self.direct.set(1., seat(id, n), 0.);
        }
        for (i, ear) in listeners.iter().enumerate() {
            let delta = c.p - ear.p;
            let local = ear.road.rot.conjugate() * delta;
            let d = delta.length();
            let pan = (local.x / (3. + 0.26 * local.z.abs())).tanh() * 0.78;
            let level = (1. - d / 40.).max(0.).powi(2);
            if id >= n {
                self.direct.set(0.8 * level, pan, d.min(40.) * rate / 343.);
            }
            // Mirror the source in the deck plane at the midpoint. Reject
            // missing road and separate branches of overlapping tracks.
            let s = (c.distance + ear.distance) * 0.5;
            let road = t.at(s);
            let a = road.local(c.p);
            let b = road.local(ear.p);
            let h = a.y + 0.75;
            let k = b.y + 1.15;
            let u = h / (h + k).max(0.01);
            let x = a.x + (b.x - a.x) * u;
            let visible = ear.wait <= 0.
                && h > 0.
                && k > 0.
                && x.abs() <= t.width
                && (c.distance - ear.distance).abs() < 45.
                && t.gap(s + a.z + (b.z - a.z) * u).is_none();
            let length = ((a.x - b.x).powi(2) + (a.z - b.z).powi(2) + (h + k).powi(2)).sqrt();
            let send = if i == id {
                0.48
            } else if n == 1 {
                0.36
            } else {
                0.23
            };
            let gain = if visible {
                send * level * (1.9 / length.max(1.9)).sqrt()
            } else {
                0.
            };
            self.echoes[i].set(
                gain,
                (seat(i, n) + pan * if n == 1 { 1. } else { 0.38 }).clamp(-0.95, 0.95),
                length.min(44.) * rate / 343.,
            );
        }
    }
}
pub struct Motor {
    sources: [Source; 4],
    count: usize,
    players: usize,
    head: usize,
    rate: f32,
    active: bool,
}
impl Motor {
    fn new(rate: f32) -> Self {
        let size = (rate * 0.14) as usize;
        Self {
            sources: std::array::from_fn(|i| Source {
                voice: Voice {
                    noise: 173 * i as u32 + 1,
                    shaft: 0.17 * i as f32,
                    ..Default::default()
                },
                direct: Path::default(),
                echoes: Default::default(),
                dry: vec![0.; size],
                filtered: vec![0.; size],
                low: 0.,
            }),
            count: 0,
            players: 0,
            head: 0,
            rate,
            active: false,
        }
    }
    pub fn offline() -> Self {
        Self::new(48000.)
    }
    pub fn open(sdl: &sdl2::Sdl) -> Option<AudioDevice<Self>> {
        let spec = AudioSpecDesired {
            freq: Some(48000),
            channels: Some(2),
            samples: Some(512),
        };
        let dev = sdl
            .audio()
            .ok()?
            .open_playback(None, &spec, |s| Self::new(s.freq as f32))
            .ok()?;
        dev.resume();
        Some(dev)
    }
    pub fn update(&mut self, cars: &[Car], players: usize, t: &Track, active: bool) {
        if !active {
            if self.active {
                for s in &mut self.sources {
                    s.dry.fill(0.);
                    s.filtered.fill(0.);
                    s.low = 0.;
                    s.voice = Voice {
                        noise: s.voice.noise,
                        shaft: s.voice.shaft,
                        ..Default::default()
                    };
                    s.direct = Path::default();
                    s.echoes = Default::default();
                }
            }
            self.active = false;
            return;
        }
        self.active = true;
        self.players = players;
        self.count = cars.len();
        for (id, (source, c)) in self.sources.iter_mut().zip(cars).enumerate() {
            source.voice.update(c, t.gap(c.distance).is_none(), active);
            source.paths(c, id, &cars[..players], t, self.rate);
        }
    }
    pub fn mix(&mut self) -> [f32; 2] {
        if !self.active {
            return [0.; 2];
        }
        let dt = 1. / self.rate;
        let mut out = [0.; 2];
        for (id, s) in self.sources[..self.count].iter_mut().enumerate() {
            let (sound, wind) = s.voice.sample(dt);
            s.low += 0.32 * (sound - s.low);
            if s.low.abs() < 1e-12 {
                s.low = 0.;
            }
            s.dry[self.head] = sound;
            s.filtered[self.head] = s.low;
            if id < self.players {
                add(&mut out, wind, seat(id, self.players));
            }
            s.direct.render(&mut out, &s.dry, self.head, dt);
            for path in &mut s.echoes[..self.players] {
                path.render(&mut out, &s.filtered, self.head, dt);
            }
        }
        self.head = (self.head + 1) % self.sources[0].dry.len();
        let gain = [0., 1., 0.74, 0.58, 0.49][self.players];
        out.map(|x| {
            let y = x * gain;
            0.35 * y / (1. + y * y).sqrt()
        })
    }
}
impl AudioCallback for Motor {
    type Channel = f32;
    fn callback(&mut self, out: &mut [f32]) {
        for frame in out.chunks_exact_mut(2) {
            frame.copy_from_slice(&self.mix());
        }
    }
}
#[test]
fn every_seat_can_be_heard_independently() {
    for n in 1..=4 {
        for id in 0..n {
            let mut cars = crate::grid(n, [0; 4]);
            for c in &mut cars {
                c.wait = 1.;
            }
            cars[id].wait = 0.;
            let mut mixer = Motor::offline();
            mixer.update(&cars[..n], n, &crate::TRACKS[0], true);
            let mut samples = [0.; 4096];
            mixer.callback(&mut samples);
            let [l, r] = samples
                .chunks_exact(2)
                .fold([0., 0.], |[l, r], v| [l + v[0].abs(), r + v[1].abs()]);
            assert!(l > 1. && r > 1.);
            if n == 1 || (n == 3 && id == 2) {
                assert_eq!(l, r)
            } else {
                assert_eq!(l > r, id % 2 == 0)
            }
        }
    }
}

#[test]
fn deck_echo_tracks_height_and_disappears_over_gaps() {
    let t = &crate::TRACKS[0];
    let mut cars = crate::grid(1, [0; 4]);
    let mut m = Motor::offline();
    cars[0].place(t, 30., 0.);
    cars[1].place(t, 34., 3.);
    m.update(&cars, 1, t, true);
    let echo = &m.sources[0].echoes[0];
    assert!((echo.delay.target - 1.9 * 48000. / 343.).abs() < 0.1);
    assert!(m.sources[1].direct.pan.target > 0. && m.sources[1].echoes[0].gain.target > 0.);
    cars[0].p.y += 2.;
    cars[0].air = true;
    m.update(&cars, 1, t, true);
    assert!(m.sources[0].echoes[0].delay.target > 800.);
    assert_eq!(m.sources[0].voice.deck.target, 0.);
    let (start, end) = t.gaps[0];
    for c in &mut cars {
        c.place(t, (start + end) * 0.5, 0.);
    }
    m.update(&cars, 1, t, true);
    assert!(m.sources[..2].iter().all(|s| s.echoes[0].gain.target == 0.));
    assert!(m.sources[1].direct.gain.target > 0.);
}

#[test]
fn passing_rival_changes_side_and_fades_with_distance() {
    let t = &crate::TRACKS[0];
    let mut cars = crate::grid(1, [0; 4]);
    cars[0].place(t, 50., 0.);
    cars[0].wait = 1.;
    for x in [-4., 4.] {
        cars[1].place(t, 50., x);
        let mut m = Motor::offline();
        m.update(&cars, 1, t, true);
        let mut channels = [0.; 2];
        for _ in 0..4800 {
            let [l, r] = m.mix();
            channels[0] += l * l;
            channels[1] += r * r;
        }
        assert!(channels[(x > 0.) as usize] > channels[(x < 0.) as usize] * 3.);
        cars[1].place(t, 95., x);
        m.update(&cars, 1, t, true);
        assert_eq!(m.sources[1].direct.gain.target, 0.);
        m.update(&cars, 1, t, false);
        assert_eq!(m.mix(), [0.; 2]);
    }
}

#[test]
fn under_power_and_coasting_have_different_timbres_at_equal_speed() {
    let t = &crate::TRACKS[0];
    let mut cars = crate::grid(2, [0; 4]);
    for c in &mut cars {
        c.v.z = 60.;
    }
    cars[0].drive_accel = 48.;
    let mut m = Motor::offline();
    m.update(&cars, 2, t, true);
    let a = &m.sources[0].voice;
    let b = &m.sources[1].voice;
    assert_eq!(a.speed.target, b.speed.target);
    assert!(a.load.target > b.load.target);
    cars[0].air = true;
    cars[0].jumped = true;
    cars[1].overdrive = 1.;
    m.update(&cars, 2, t, true);
    assert_eq!(m.sources[0].voice.jump, 1.);
    assert_eq!(m.sources[0].voice.load.target, 0.);
    assert_eq!(m.sources[1].voice.jump, 0.);
    assert_eq!(m.sources[1].voice.burner.target, 1.);
}

#[test]
fn leaving_the_edge_keeps_audio_without_firing_jump_or_blast() {
    let t = &crate::TRACKS[0];
    let mut c = Car::new(t.width + 3.);
    c.v.z = 60.;
    let mut m = Motor::offline();
    m.update(std::slice::from_ref(&c), 1, t, true);
    m.callback(&mut [0.; 4096]);
    for _ in 0..120 {
        crate::race::tick(std::slice::from_mut(&mut c), t, [Default::default()]);
        m.update(std::slice::from_ref(&c), 1, t, true);
        let v = &m.sources[0].voice;
        assert!(c.air && v.running && v.jump == 0. && v.blast == 0.);
        let power: f32 = (0..400).map(|_| m.mix()[0].powi(2)).sum();
        assert!(power > 0.001);
    }
}

#[test]
fn barrier_blast_has_an_attack_and_tail_while_motor_is_off() {
    let t = &crate::TRACKS[6];
    let (at, x) = t.blocks[0];
    let mut c = Car::new(x);
    c.place(t, at - 3., x);
    c.v = c.road.forward() * 60.;
    let mut m = Motor::offline();
    crate::race::tick(std::slice::from_mut(&mut c), t, [Default::default()]);
    assert!(c.exploded);
    let mut energy = [0.; 15];
    for e in &mut energy {
        m.update(std::slice::from_ref(&c), 1, t, true);
        assert!(!m.sources[0].voice.running);
        *e = (0..4800).map(|_| m.mix()[0].powi(2)).sum::<f32>();
    }
    assert!(energy[0] > energy[3] && energy[3] > 0.01 && energy[14] < 0.001);
}
