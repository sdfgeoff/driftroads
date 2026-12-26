//! Deterministic offscreen stills and video streams for visual checks.
use crate::{
    audio, grid,
    race::*,
    render::{Page, Reference, Render},
    Session,
};
use glow::HasContext;
use std::{fs::File, io::Write};

enum Mode {
    Still(String),
    Tour,
    Lineup,
    Race(&'static str),
    Reel,
    Finish,
    Ram,
}
pub struct Capture {
    mode: Mode,
    frame: u32,
    result_frames: u32,
    recording: Option<(File, File, audio::Motor)>,
    pixels: Vec<u8>,
}
fn course(name: &str) -> usize {
    TRACKS
        .iter()
        .position(|t| t.name == name)
        .expect("missing preview course")
}
impl Capture {
    pub fn requested() -> Result<Option<Self>, String> {
        let Some(arg) = std::env::args().nth(1) else {
            return Ok(None);
        };
        let mode = match arg.as_str() {
            name if Reference::shot(name).is_some() => Mode::Still(arg),
            "--tour" => Mode::Tour,
            "--lineup" => Mode::Lineup,
            "--reel" => Mode::Reel,
            "--edge-reel" => Mode::Race("BARRICADE"),
            "--ram-reel" => Mode::Ram,
            "--finish-reel" => Mode::Finish,
            "--swing-reel" => Mode::Race("SWING SHIFT"),
            "--crossflow-reel" => Mode::Race("CROSSFLOW"),
            "--breaker-reel" => Mode::Race("BREAKER"),
            "--orbit-reel" => Mode::Race("ORBITAL"),
            "--vertigo-reel" => Mode::Race("VERTIGO"),
            "--menu" | "--map" | "--vertigo" | "--orbital" | "--loop" | "--inverted"
            | "--climb" | "--cars" | "--cars2" | "--cars3" | "--cars4" | "--four" | "--three"
            | "--switchback" | "--barriers" | "--results" | "--waiting" | "--beam" | "--impact"
            | "--obstacle" | "--settings" | "--controls" | "--mixed" | "--split" | "--solo"
            | "--gap" | "--garage" | "--front" | "--interior" | "--console" | "--driver" => {
                Mode::Still(arg)
            }
            _ => return Err(format!("Unknown preview option {arg}")),
        };
        std::fs::create_dir_all("target").map_err(|e| e.to_string())?;
        let recording = if matches!(mode, Mode::Reel | Mode::Finish | Mode::Ram | Mode::Race(_)) {
            Some((
                File::create("target/motor.f32").map_err(|e| e.to_string())?,
                File::create("target/stereo.f32").map_err(|e| e.to_string())?,
                audio::Motor::offline(),
            ))
        } else {
            None
        };
        Ok(Some(Self {
            mode,
            frame: 0,
            result_frames: 0,
            recording,
            pixels: vec![],
        }))
    }
    pub fn reference(&self) -> Option<Reference> {
        if let Mode::Still(ref name) = self.mode {
            Reference::shot(name)
        } else {
            None
        }
    }
    pub fn video(&self) -> bool {
        !matches!(self.mode, Mode::Still(_))
    }
    pub fn setup(&self, r: &mut Render, game: &mut Session) {
        if let Mode::Still(ref arg) = self.mode {
            let name = arg.as_str();
            r.rig.preview(name);
            if name == "--mixed" {
                r.rig.cockpit[1] = true;
                r.rig.toggle_lights(0);
                r.rig.advance(1.);
            }
            if let Some(id) = std::env::args().skip(2).find_map(|a| {
                a.strip_prefix("--car=")
                    .and_then(|n| CHASSIS.iter().position(|c| c.name.eq_ignore_ascii_case(n)))
            }) {
                r.rig.model[0] = id;
            }
            if let Some(shot) = self.reference() {
                r.reference = Some(if r.rig.model[0] == 1 {
                    shot.wider()
                } else {
                    shot
                });
                r.rig.lamps[0] = shot.lamps as i32 as f32;
            }
            if std::env::args().skip(2).any(|a| a == "--lights-off") {
                for id in 0..4 {
                    r.rig.toggle_lights(id);
                }
                r.rig.advance(1.);
            }
            game.players = match name {
                "--mixed" | "--split" | "--cars2" => 2,
                "--cars3" | "--three" => 3,
                "--cars4" | "--four" | "--waiting" | "--results" => 4,
                _ => 1,
            };
            if game.players >= 3 {
                r.rig.model = if name == "--cars4" {
                    [1, 2, 3, 4]
                } else {
                    [0, 1, 2, 4]
                };
                r.rig.paint = [0; 4];
            }
            game.menu = !matches!(
                name,
                "--driver"
                    | "--solo"
                    | "--mixed"
                    | "--split"
                    | "--gap"
                    | "--four"
                    | "--three"
                    | "--waiting"
                    | "--results"
                    | "--beam"
                    | "--impact"
                    | "--obstacle"
                    | "--loop"
                    | "--inverted"
                    | "--climb"
            );
            game.level = match name {
                "--switchback" => course("SWITCHBACK"),
                "--vertigo" => course("VERTIGO"),
                "--orbital" | "--loop" | "--inverted" | "--climb" => course("ORBITAL"),
                "--barriers" | "--beam" | "--impact" | "--obstacle" => course("BARRICADE"),
                _ => 0,
            };
            r.rig.select_map(game.level);
            game.time = 2.;
            if !game.menu {
                game.cars = grid(game.players, r.rig.model);
                let track = &TRACKS[game.level];
                if matches!(name, "--waiting" | "--results") {
                    game.time = 0.;
                    for (id, car) in game.cars.iter_mut().enumerate() {
                        car.place(track, track.end() - 12. - id as f32 * 14., car.p.x);
                        car.v = car.road.forward() * 60.;
                    }
                    for _ in 0..if name == "--waiting" { 45 } else { 480 } {
                        tick(&mut game.cars, track, [Input::default(); 4]);
                        game.time += DT;
                    }
                    game.finished = results_ready(&game.cars);
                    return;
                }
                let start = match name {
                    "--gap" => 479.,
                    "--loop" => 50.,
                    "--inverted" => 313.,
                    "--climb" => 215.,
                    "--beam" => 174.,
                    "--obstacle" => 105.,
                    _ => 102.,
                };
                for car in &mut game.cars {
                    car.place(track, start, car.p.x);
                    car.v = car.road.forward() * 61.;
                }
                if name == "--impact" {
                    let (at, offset) = track.blocks[0];
                    game.cars[0].place(track, at - 3., offset);
                    game.cars[0].v = game.cars[0].road.forward() * 61.;
                    for _ in 0..24 {
                        tick(&mut game.cars, track, [Input::default(); 2]);
                    }
                } else if name == "--beam" {
                    game.cars[0].place(track, start, -2.);
                    game.cars[0].braking = true;
                    game.cars[1].place(track, start + 5., 4.);
                    for car in &mut game.cars {
                        car.v = glam::Vec3::ZERO;
                    }
                } else {
                    for _ in 0..93 {
                        let keys: Vec<_> = game.cars.iter().map(|c| c.ai(track)).collect();
                        tick(&mut game.cars, track, keys);
                    }
                }
                game.time = game.cars[0].distance / 38.;
            }
        } else {
            if matches!(self.mode, Mode::Lineup | Mode::Finish) {
                game.players = 4;
                if matches!(self.mode, Mode::Lineup) {
                    game.level = course("VERTIGO");
                }
                r.rig.model = [1, 2, 3, 4];
                r.rig.paint = [0; 4];
            }
            game.cars = grid(game.players, r.rig.model);
            if let Mode::Race(name) = self.mode {
                game.level = course(name);
            }
            if matches!(self.mode, Mode::Ram) {
                let t = &TRACKS[0];
                game.cars[0].place(t, 0., -0.9);
                game.cars[1].place(t, 13., 0.9);
                game.cars[0].v = glam::Vec3::Z * 92.;
                game.cars[1].v = glam::Vec3::Z * 60.;
            }
            if matches!(self.mode, Mode::Finish) {
                game.level = 0;
                let t = &TRACKS[0];
                r.rig.select_map(0);
                for (i, c) in game.cars.iter_mut().enumerate() {
                    c.place(t, t.end() - 46. - i as f32 * 12., c.p.x);
                    c.v = c.road.forward() * 60.;
                }
            }
            game.menu = matches!(self.mode, Mode::Tour | Mode::Lineup);
            game.time = 0.;
        }
    }
    pub fn advance(&self, r: &mut Render, game: &mut Session) {
        match self.mode {
            Mode::Still(_) => {}
            Mode::Lineup => {
                r.rig.page = if self.frame < 330 {
                    Page::Map
                } else {
                    Page::Cars
                };
                r.rig.select_map(game.level);
                r.rig.advance(1. / 30.);
            }
            Mode::Tour => r.rig.tour(self.frame),
            Mode::Ram => {
                for _ in 0..2 {
                    tick(
                        &mut game.cars,
                        &TRACKS[0],
                        [
                            Input {
                                gas: true,
                                ..Default::default()
                            },
                            Input::default(),
                        ],
                    );
                    game.time += DT;
                }
            }
            Mode::Finish => {
                for _ in 0..4 {
                    if game.finished {
                        break;
                    }
                    tick(&mut game.cars, &TRACKS[0], [Input::default(); 4]);
                    game.time += DT;
                    game.finished = results_ready(&game.cars);
                }
            }
            Mode::Race(_) | Mode::Reel => {
                let t = &TRACKS[game.level];
                for _ in 0..4 {
                    let c = &game.cars[0];
                    let mut k = c.pilot(t, -2.2);
                    if matches!(self.mode, Mode::Reel) {
                        k.overdrive = game.time < 1.6 || c.distance > 270.;
                        k.brake = (1.76..2.38).contains(&game.time);
                        if (1.6..1.76).contains(&game.time) {
                            k.steer = -0.87;
                        }
                    }
                    if matches!(self.mode, Mode::Race("BARRICADE")) {
                        k = Input {
                            gas: true,
                            overdrive: (1.2..1.4).contains(&game.time),
                            steer: if (1.3..1.65).contains(&game.time) {
                                1.
                            } else if (1.95..2.35).contains(&game.time) {
                                -1.
                            } else {
                                0.
                            },
                            ..Default::default()
                        };
                    }
                    let k2 = game.cars[1].ai(t);
                    tick(&mut game.cars, t, [k, k2]);
                    game.finished = results_ready(&game.cars);
                    game.time += DT;
                }
            }
        }
    }
    /// Returns true once the last frame has been written.
    pub fn write(
        &mut self,
        r: &Render,
        game: &Session,
        (w, h): (u32, u32),
    ) -> Result<bool, String> {
        self.pixels.resize((w * h * 3) as usize, 0);
        let buf = &mut self.pixels;
        unsafe {
            r.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            r.gl.read_pixels(
                0,
                0,
                w as i32,
                h as i32,
                glow::RGB,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(buf)),
            );
            assert_eq!(r.gl.get_error(), 0);
        }
        if !matches!(self.mode, Mode::Still(_)) {
            std::io::stdout()
                .lock()
                .write_all(buf)
                .map_err(|e| e.to_string())?;
            if let Some((audio, stereo, synth)) = self.recording.as_mut() {
                let mut samples = [0f32; 1600];
                synth.update(
                    &game.cars,
                    game.players,
                    &TRACKS[game.level],
                    !game.finished,
                );
                let mut frames = [[0f32; 2]; 1600];
                for (mono, frame) in samples.iter_mut().zip(&mut frames) {
                    *frame = synth.mix();
                    *mono = (frame[0] + frame[1]) * 0.5;
                }
                stereo
                    .write_all(bytemuck::cast_slice(&frames))
                    .map_err(|e| e.to_string())?;
                audio
                    .write_all(bytemuck::cast_slice(&samples))
                    .map_err(|e| e.to_string())?;
            }

            self.frame += 1;
            if game.finished {
                self.result_frames += 1;
            }
            return Ok(match self.mode {
                Mode::Ram => self.frame >= 100,
                Mode::Race("BARRICADE") => self.frame >= 225,
                Mode::Finish | Mode::Race(_) => self.result_frames >= 60 || self.frame >= 2400,
                _ => self.frame >= 600,
            });
        }
        let mut out =
            std::io::BufWriter::new(File::create("target/preview.ppm").map_err(|e| e.to_string())?);
        writeln!(out, "P6\n{w} {h}\n255").map_err(|e| e.to_string())?;
        for row in buf.chunks_exact(w as usize * 3).rev() {
            out.write_all(row).map_err(|e| e.to_string())?;
        }
        out.flush().map_err(|e| e.to_string())?;
        Ok(true)
    }
}
