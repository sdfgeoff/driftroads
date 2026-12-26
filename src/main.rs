mod audio;
mod benchmark;
#[cfg(target_os = "emscripten")]
mod browser;
mod capture;
mod pads;
mod race;
mod render;
mod track;

#[cfg(test)]
use pads::BINDINGS;
use race::*;
use render::*;
use sdl2::{
    event::Event,
    keyboard::{Keycode as K, Scancode as S},
    video::GLProfile,
};
use std::time::Instant;

fn grid(players: usize, models: [usize; 4]) -> Vec<Car> {
    let count = players.max(2);
    (0..count)
        .map(|i| {
            let mut car = Car::new((i as f32 - (count - 1) as f32 * 0.5) * 3.6);
            car.chassis = &CHASSIS[models[i]];
            car
        })
        .collect()
}
fn race_click(
    (x, y): (i32, i32),
    (w, h): (u32, u32),
    players: usize,
    paused: bool,
    finished: bool,
) -> Option<K> {
    if w < 2 || h < 2 {
        return None;
    }
    let panels = if paused || finished { 1 } else { players };
    let [l, t, vw, vh] = (0..panels)
        .map(|id| viewport(id, panels, (w, h)))
        .find(|&[l, t, vw, vh]| (l..l + vw).contains(&x) && (t..t + vh).contains(&y))?;
    let scale = 720. / vh as f32;
    let width = vw as f32 * scale;
    let x = (x - l) as f32 * scale;
    let y = (y - t) as f32 * scale;
    if !finished && !paused {
        return (x > width - 55. && y < 52.).then_some(K::P);
    }
    let size = (width / 520.).min(1.);
    let u = (x - width * 0.5) / size + 210.;
    if !(0.0..52.).contains(&(y - action_row(finished)))
        || !(0.0..420.).contains(&u)
        || u % 140. >= 134.
    {
        return None;
    }
    let keys = if finished {
        [K::R, K::N, K::Escape]
    } else {
        [K::P, K::R, K::Escape]
    };
    Some(keys[(u / 140.) as usize])
}

struct Session {
    cars: Vec<Car>,
    level: usize,
    players: usize,
    menu: bool,
    paused: bool,
    finished: bool,
    time: f32,
    steering: [f32; 4],
}
impl Session {
    fn menu(players: usize, level: usize) -> Self {
        Self {
            cars: grid(4, [0; 4]),
            players,
            level,
            menu: true,
            paused: false,
            finished: false,
            time: -3.,
            steering: [0.; 4],
        }
    }
    fn start(&mut self, r: &mut Render) {
        r.rig.start();
        self.cars = grid(self.players, r.rig.model);
        self.menu = false;
        self.paused = false;
        self.finished = false;
        self.time = -3.;
        self.steering = [0.; 4];
    }
}
fn main() -> Result<(), String> {
    let bench = std::env::args().nth(1).as_deref() == Some("--benchmark");
    let mut capture = if bench {
        None
    } else {
        capture::Capture::requested()?
    };
    let reel = capture.as_ref().is_some_and(capture::Capture::video);
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let attr = video.gl_attr();
    if cfg!(target_os = "emscripten") {
        attr.set_context_profile(GLProfile::GLES);
        attr.set_context_version(3, 0);
    } else {
        attr.set_context_profile(GLProfile::Core);
        attr.set_context_version(3, 3);
    }
    attr.set_depth_size(24);
    let size = capture
        .as_ref()
        .and_then(capture::Capture::reference)
        .map(|shot| shot.size)
        .unwrap_or(if reel { (960, 540) } else { (1280, 720) });
    let make_window = || {
        video
            .window("Driftroads 3D", size.0, size.1)
            .opengl()
            .resizable()
            .position_centered()
            .build()
    };
    attr.set_multisample_buffers(1);
    attr.set_multisample_samples(4);
    let window = make_window()
        .or_else(|_| {
            attr.set_multisample_buffers(0);
            attr.set_multisample_samples(0);
            make_window()
        })
        .map_err(|e| e.to_string())?;
    let _context = window.gl_create_context()?;
    let _ = video.gl_set_swap_interval(1);
    let mut r = unsafe {
        Render::new(glow::Context::from_loader_function(|s| {
            video.gl_get_proc_address(s).cast()
        }))
    };
    if bench || capture.is_some() {
        for option in std::env::args().skip(2) {
            match option.as_str() {
                "--sky-only" => r.rig.reflections = false,
                "--no-shadows" => r.rig.shadows = false,
                _ => {}
            }
        }
    }
    if bench {
        benchmark::run(&mut r, window.drawable_size());
        return Ok(());
    }
    let mut motor = audio::Motor::open(&sdl);
    let mut muted = false;
    let mut pads = pads::Pads::new(&sdl);
    if capture.is_none() {
        r.rig.controls.load();
    }
    let mut events = sdl.event_pump()?;

    let mut game = Session::menu(1, 0);
    if let Some(c) = &capture {
        c.setup(&mut r, &mut game);
    }
    let mut last = Instant::now();
    let mut acc = 0.;
    let runtime = (sdl, video, _context);
    let frame = move || -> Result<bool, String> {
        let _keep_alive = &runtime;
        for e in events.poll_iter() {
            let Some(e) = pads.translate(
                e,
                game.players,
                game.menu.then_some(r.rig.page),
                game.finished,
                &mut r.rig.controls,
            ) else {
                continue;
            };
            if game.menu {
                let action = r
                    .rig
                    .navigate(&e, window.size(), &mut game.level, &mut game.players);
                match action {
                    Action::Quit if cfg!(target_os = "emscripten") => continue,
                    Action::Quit => return Ok(false),
                    Action::None => continue,
                    Action::Start => {
                        game.start(&mut r);
                        continue;
                    }
                }
            }
            if let (
                false,
                Event::KeyDown {
                    repeat: false,
                    scancode: Some(s),
                    ..
                },
            ) = (game.paused || game.finished, &e)
            {
                if let Some((id, a)) = r.rig.controls.toggle(game.players, *s) {
                    if a == 6 {
                        r.rig.cockpit[id] ^= true;
                    } else {
                        r.rig.toggle_lights(id);
                    }
                    continue;
                }
            }
            let key = match e {
                Event::Quit { .. } => return Ok(false),
                Event::KeyDown {
                    keycode: Some(key),
                    repeat: false,
                    ..
                } => key,
                Event::MouseButtonDown {
                    mouse_btn: sdl2::mouse::MouseButton::Left,
                    x,
                    y,
                    ..
                } => {
                    let (w, h) = window.size();
                    let Some(k) =
                        race_click((x, y), (w, h), game.players, game.paused, game.finished)
                    else {
                        continue;
                    };
                    k
                }
                _ => continue,
            };
            match key {
                K::Escape => {
                    r.rig.start();
                    game = Session::menu(game.players, game.level);
                }

                K::M => muted = !muted,

                K::P if !game.menu && !game.finished => game.paused = !game.paused,
                K::N if !game.menu && game.finished => {
                    game.level = (game.level + 1) % TRACKS.len();
                    game.start(&mut r);
                }
                K::R if game.paused || game.finished => {
                    game.start(&mut r);
                }
                _ => {}
            }
        }
        r.rig.controls.save();
        let t = &TRACKS[game.level];
        let now = Instant::now();
        acc += (now - last).as_secs_f32().min(0.1);
        last = now;
        let state = events.keyboard_state();
        let down = |k| state.is_scancode_pressed(k);
        if let Some(c) = &capture {
            acc = 0.;
            c.advance(&mut r, &mut game);
        }
        while acc >= DT {
            acc -= DT;
            let axis = |a, b| down(a) as i32 as f32 - down(b) as i32 as f32;
            r.rig.orbit(
                axis(S::Right, S::Left) * DT * 1.7,
                axis(S::Up, S::Down) * DT,
                axis(S::Minus, S::Equals) * DT * 3.,
            );
            if !game.paused || game.menu {
                r.rig.advance(DT);
            }
            if !game.menu && !game.paused && !game.finished {
                game.time += DT;
                if game.time >= 0. {
                    let mut controls = [Input::default(); 4];
                    if game.players == 1 {
                        controls[1] = game.cars[1].ai(t);
                    }
                    for (id, input) in controls.iter_mut().enumerate().take(game.players) {
                        *input =
                            r.rig
                                .controls
                                .keyboard(id, game.players, &mut game.steering[id], down);
                        pads.inputs(&r.rig.controls, game.players, id, input);
                    }
                    let n = game.cars.len();
                    tick(&mut game.cars, t, &controls[..n]);
                    game.finished = results_ready(&game.cars);
                }
            }
        }
        if let Some(m) = motor.as_mut() {
            m.lock().update(
                &game.cars,
                game.players,
                &TRACKS[game.level],
                !muted && !game.menu && !game.paused && !game.finished && game.time >= 0.,
            );
        }
        let (w, h) = window.drawable_size();
        if w < 2 || h < 2 {
            return Ok(true);
        }

        r.frame(&game, (w, h));
        if let Some(c) = &mut capture {
            return Ok(!c.write(&r, &game, (w, h))?);
        }
        window.gl_swap_window();
        Ok(true)
    };
    #[cfg(target_os = "emscripten")]
    browser::run(Box::new(frame));
    #[cfg(not(target_os = "emscripten"))]
    {
        let mut frame = frame;
        while frame()? {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    Ok(())
}

#[test]
fn pointer_actions_on_all_panels() {
    for n in 1..=4 {
        for id in 0..n {
            let [x, y, w, _] = viewport(id, n, (1280, 720));
            assert_eq!(
                race_click((x + w - 10, y + 9), (1280, 720), n, false, false),
                Some(K::P)
            );
        }
        assert_eq!(
            race_click((640, 136), (1280, 720), n, false, true),
            Some(K::N)
        );
        assert_eq!(
            race_click((640, 305), (1280, 720), n, true, false),
            Some(K::R)
        );
    }
}
