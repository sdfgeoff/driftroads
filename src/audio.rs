// Phase-continuous twin oscillators, filtered wind noise and short transients.
use crate::race::Car;
use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};
use std::f32::consts::TAU;
#[derive(Default)]
pub struct Motor {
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
impl Motor {
    pub fn offline() -> Self {
        Self {
            rate: 48000.,
            ..Self::default()
        }
    }
    pub fn open(sdl: &sdl2::Sdl) -> Option<AudioDevice<Self>> {
        let spec = AudioSpecDesired {
            freq: Some(48000),
            channels: Some(1),
            samples: Some(512),
        };
        let dev = sdl
            .audio()
            .ok()?
            .open_playback(None, &spec, |s| Self {
                rate: s.freq as f32,
                ..Default::default()
            })
            .ok()?;
        dev.resume();
        Some(dev)
    }
    pub fn update(&mut self, c: &Car, active: bool) {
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
}
impl AudioCallback for Motor {
    type Channel = f32;
    fn callback(&mut self, out: &mut [f32]) {
        for sample in out {
            self.hz += (self.target - self.hz) * 0.0006;
            self.gain += (self.volume - self.gain) * 0.002;
            self.phase = (self.phase + self.hz / self.rate).fract();
            let p = TAU * self.phase;
            self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
            self.wind += ((self.noise as i32 as f32 / 2147483648.) - self.wind) * 0.15;
            self.burst *= 0.99989;
            self.thud *= 0.9996;
            self.blast *= 0.99987;
            *sample = self.blast * (self.wind * 0.65 + 0.2 * (self.blast * 130.).sin())
                + self.gain
                    * (0.072 * p.sin()
                        + 0.032 * (2. * p).sin()
                        + 0.011 * (5. * p).sin()
                        + self.wind * (self.gain * 0.14 + self.burst * 0.6)
                        + self.thud * (self.wind * 0.5 + 0.25 * (self.thud * 65.).sin()));
        }
    }
}
