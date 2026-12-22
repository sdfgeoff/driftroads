// Phase-continuous twin oscillators, filtered wind noise and short transients.
use crate::race::Car;
use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};
use std::f32::consts::TAU;
#[derive(Default)]
struct Voice {
    hz: f32,
    target: f32,
    volume: f32,
    gain: f32,
    phase: f32,
    wind: f32,
    noise: u32,
    air: bool,
    boost: bool,
    hit: bool,
    exploded: bool,
    blast: f32,
    burst: f32,
    thud: f32,
    rate: f32,
}
impl Voice {
    fn update(&mut self, c: &Car, active: bool) {
        let speed = c.v.length().min(90.);
        self.target = 48. + speed * 1.55 + if c.air { 22. } else { 0. };
        self.volume = if active && c.wait <= 0. {
            0.35 + speed * 0.006
        } else {
            0.
        };
        if active {
            if c.exploded && !self.exploded {
                self.blast = 1.;
            }
            if c.air && !self.air || c.boost > 0. && !self.boost {
                self.burst = 1.;
            }
            if self.air && !c.air || c.impact > 0. && !self.hit {
                self.thud = 1.;
            }
        }
        if !active {
            self.blast = 0.;
        }
        self.exploded = c.exploded;
        self.air = c.air;
        self.hit = c.impact > 0.;
        self.boost = c.boost > 0.;
    }
    fn sample(&mut self) -> f32 {
        self.hz += (self.target - self.hz) * 0.0006;
        self.gain += (self.volume - self.gain) * 0.002;
        self.phase = (self.phase + self.hz / self.rate).fract();
        let p = TAU * self.phase;
        self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
        self.wind += ((self.noise as i32 as f32 / 2147483648.) - self.wind) * 0.15;
        self.burst *= 0.99989;
        self.thud *= 0.9996;
        self.blast *= 0.99987;
        self.blast * (self.wind * 0.65 + 0.2 * (self.blast * 130.).sin())
            + self.gain
                * (0.072 * p.sin()
                    + 0.032 * (2. * p).sin()
                    + 0.011 * (5. * p).sin()
                    + self.wind * (self.gain * 0.14 + self.burst * 0.6)
                    + self.thud * (self.wind * 0.5 + 0.25 * (self.thud * 65.).sin()))
    }
}

pub struct Motor {
    voices: [Voice; 4],
    players: usize,
}
impl Motor {
    fn new(rate: f32) -> Self {
        Self {
            voices: std::array::from_fn(|i| Voice {
                rate,
                noise: i as u32 * 173,
                ..Default::default()
            }),
            players: 0,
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
    pub fn update(&mut self, cars: &[Car], active: bool) {
        self.players = cars.len();
        for (i, (voice, c)) in self.voices.iter_mut().zip(cars).enumerate() {
            voice.update(c, active && c.finish_age() < crate::race::COAST);
            // Slight pitch differences keep identical starts from phase locking.
            voice.target *= 1. + i as f32 * 0.027;
        }
    }
    fn mix(&mut self) -> [f32; 2] {
        let mut out = [0.; 2];
        for (i, voice) in self.voices[..self.players].iter_mut().enumerate() {
            let sample = voice.sample();
            let pan = match (self.players, i) {
                (1, _) | (3, 2) => 0.,
                (_, 0 | 2) => -0.48,
                _ => 0.48,
            };
            out[0] += sample * (1. - pan);
            out[1] += sample * (1. + pan);
        }
        let gain = [0., 1., 0.67, 0.55, 0.47][self.players];
        out.map(|s| (s * gain).clamp(-1., 1.))
    }
    pub fn mono(&mut self, out: &mut [f32]) {
        for sample in out {
            let [l, r] = self.mix();
            *sample = (l + r) * 0.5;
        }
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
            mixer.update(&cars[..n], true);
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
