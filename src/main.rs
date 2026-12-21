mod audio;
mod race;
mod render;
use glow::HasContext;
use race::*;
use render::*;
use sdl2::{
    event::Event,
    keyboard::{Keycode as K, Scancode as S},
    video::GLProfile,
};
use std::time::Instant;

fn grid() -> [Car; 2] {
    [Car::new(-2.), Car::new(2.)]
}
fn race_click(
    (x, y): (i32, i32),
    (w, h): (u32, u32),
    split: bool,
    paused: bool,
    finished: bool,
) -> Option<K> {
    if w < 2 || h < 2 {
        return None;
    }
    let scale = 720. / h as f32;
    let width = (w / if split { 2 } else { 1 }) as f32 * scale;
    let x = (x as f32 * scale) % width;
    let y = y as f32 * scale;
    if !finished && !paused {
        return (x > width - 55. && y < 52.).then_some(K::P);
    }
    let size = (width / 520.).min(1.);
    let u = (x - width * 0.5) / size + 210.;
    if !(279.0..331.).contains(&y) || !(0.0..420.).contains(&u) || u % 140. >= 134. {
        return None;
    }
    let keys = if finished {
        [K::R, K::N, K::Escape]
    } else {
        [K::P, K::R, K::Escape]
    };
    Some(keys[(u / 140.) as usize])
}
fn main() -> Result<(), String> {
    let tour = std::env::args().any(|a| a == "--tour");
    let reel = tour || std::env::args().any(|a| a == "--reel");
    let mut frame = 0;
    let mut recording = if reel && !tour {
        Some(std::fs::File::create("target/motor.f32").unwrap())
    } else {
        None
    };
    let mut synth = audio::Motor::offline();
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let attr = video.gl_attr();
    attr.set_context_profile(GLProfile::Core);
    attr.set_context_version(3, 3);
    attr.set_depth_size(24);
    let make_window = || {
        video
            .window(
                "Driftroads 3D",
                if reel { 960 } else { 1280 },
                if reel { 540 } else { 720 },
            )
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
    let mut motor = audio::Motor::open(&sdl);
    let mut muted = false;
    let mut events = sdl.event_pump()?;
    let mut cars = grid();
    let mut level = 0;
    let mut split = false;
    let mut menu = true;
    let mut paused = false;
    let mut time = -3.;
    let mut win = None;
    let mut last = Instant::now();
    let mut acc = 0.;
    let mut steering = [0f32; 2];
    let preview = std::env::args().nth(1).filter(|v| {
        matches!(
            v.as_str(),
            "--menu"
                | "--map"
                | "--cars"
                | "--controls"
                | "--split"
                | "--solo"
                | "--gap"
                | "--garage"
                | "--front"
                | "--interior"
                | "--console"
                | "--driver"
        )
    });
    if let Some(name) = preview.as_deref() {
        r.rig.preview(name);
        split = preview.as_deref() == Some("--split");
        menu = !matches!(name, "--driver" | "--solo" | "--split" | "--gap");
        time = 2.;
        if !menu {
            let start = if preview.as_deref() == Some("--gap") {
                479.
            } else {
                102.
            };
            for car in &mut cars {
                car.p.z = start;
                car.p.x += TRACKS[0].x(start);
                car.v.z = 61.;
            }
            for _ in 0..93 {
                let k = cars[1].ai(&TRACKS[0]);
                let mut left = cars[0].ai(&TRACKS[0]);
                left.steer =
                    ((TRACKS[0].x(cars[0].p.z + 19.) - 1.8 - cars[0].p.x) / 19.).atan() / 0.78;
                tick(&mut cars, &TRACKS[0], [left, k]);
            }
            time = cars[0].p.z / 38.;
        }
    }
    if reel {
        menu = tour;
        time = 0.;
    }
    'game: loop {
        for e in events.poll_iter() {
            if menu {
                match r.rig.navigate(&e, window.size(), &mut level, &mut split) {
                    Action::Quit => break 'game,
                    Action::None => continue,
                    Action::Start => {
                        r.rig.start();
                        menu = false;
                        paused = false;
                        cars = grid();
                        steering = [0.; 2];
                        time = -3.;
                        win = None;
                        continue;
                    }
                }
            }
            let key = match e {
                Event::Quit { .. } => break 'game,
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
                    let Some(k) = race_click((x, y), (w, h), split, paused, win.is_some()) else {
                        continue;
                    };
                    k
                }
                _ => continue,
            };
            match key {
                K::Escape => {
                    r.rig.start();
                    menu = true;
                    cars = grid();
                    steering = [0.; 2];
                }
                K::H => r.rig.toggle_lights(),
                K::C => r.rig.cockpit = !r.rig.cockpit,
                K::M => muted = !muted,
                K::V => r.shake = !r.shake,
                K::P if !menu && win.is_none() => paused = !paused,
                K::N if !menu && win.is_some() => {
                    level = (level + 1) % TRACKS.len();
                    cars = grid();
                    steering = [0.; 2];
                    time = -3.;
                    win = None;
                }
                K::Return | K::R => {
                    r.rig.start();
                    menu = false;
                    paused = false;
                    cars = grid();
                    steering = [0.; 2];
                    time = -3.;
                    win = None;
                }
                _ => {}
            }
        }
        let t = &TRACKS[level];
        let now = Instant::now();
        acc += (now - last).as_secs_f32().min(0.1);
        last = now;
        let state = events.keyboard_state();
        let down = |k| state.is_scancode_pressed(k);
        let input = |l, right, g, b, j| Input {
            steer: down(right) as i32 as f32 - down(l) as i32 as f32,
            gas: down(g),
            brake: down(b),
            jump: down(j),
        };
        if tour {
            acc = 0.;
            r.rig.tour(frame);
        } else if reel {
            acc = 0.;
            for _ in 0..4 {
                let c = &cars[0];
                let look = 6. + c.v.z * 0.23;
                let k = Input {
                    steer: if (1.6..1.76).contains(&time) {
                        -0.87
                    } else {
                        ((t.x(c.p.z + look) - 1.65 - c.p.x) / look).atan() / 0.78
                    },
                    gas: time < 1.6 || c.p.z > 270.,
                    jump: (533.0..540.).contains(&c.p.z),
                    brake: (1.76..2.38).contains(&time),
                };
                let k2 = cars[1].ai(t);
                tick(&mut cars, t, [k, k2]);
                time += DT;
            }
        }
        while acc >= DT {
            acc -= DT;
            let axis = |a, b| down(a) as i32 as f32 - down(b) as i32 as f32;
            r.rig.orbit(
                axis(S::Right, S::Left) * DT * 1.7,
                axis(S::Up, S::Down) * DT,
                axis(S::Minus, S::Equals) * DT * 3.,
            );
            if !paused || menu {
                r.rig.advance(DT);
            }
            if !menu && !paused && win.is_none() {
                time += DT;
                if time >= 0. {
                    let k = input(S::A, S::D, S::W, S::S, S::Space);
                    let k2 = if split {
                        input(S::Left, S::Right, S::Up, S::Down, S::RShift)
                    } else {
                        cars[1].ai(t)
                    };
                    let mut controls = [k, k2];
                    // Short taps make small corrections. Holding the key gives full lock.
                    for i in 0..if split { 2 } else { 1 } {
                        let direction = controls[i].steer;
                        steering[i] = if direction == 0. {
                            0.
                        } else if steering[i] * direction <= 0. {
                            direction * 0.37
                        } else {
                            direction * (steering[i].abs() + DT * 2.8).min(1.)
                        };
                        controls[i].steer = steering[i];
                    }
                    tick(&mut cars, t, controls);
                    if cars.iter().any(|c| c.p.z >= t.end() && c.wait <= 0.) {
                        win = Some(
                            if cars[0].wait <= 0.
                                && (cars[1].wait > 0. || cars[0].p.z >= cars[1].p.z)
                            {
                                0
                            } else {
                                1
                            },
                        );
                    }
                }
            }
        }
        if let Some(m) = motor.as_mut() {
            m.lock().update(
                &cars[0],
                !muted && !menu && !paused && win.is_none() && time >= 0.,
            );
        }
        let (w, h) = window.drawable_size();
        if w < 2 || h < 2 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            continue;
        }
        unsafe {
            r.gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        let count = if split && !menu { 2 } else { 1 };
        let vw = w / count;
        for i in 0..count {
            let id = if menu { r.rig.player } else { i as usize };
            let width = 720. * vw as f32 / h as f32;
            r.view(
                [(i * vw) as i32, 0, vw as i32, h as i32],
                t,
                &cars,
                id,
                menu,
            );
            if menu {
                r.menu(width, level, split);
            } else {
                let c = &cars[id];
                if !r.rig.cockpit || c.wait > 0. {
                    r.gauge(width, c);
                }
                let tint = if id == 0 { CY } else { PK };
                r.rect(0., 0., width, 61., 0x07081a);
                r.rect(20., 48., width - 40., 2., 0x313052);
                r.text(20., 16., 2.4, &format!("P{}   {}", id + 1, t.name), tint);
                r.text(
                    width - 158.,
                    16.,
                    2.4,
                    &format!("{:06.2}", time.max(0.)),
                    WHITE,
                );
                if !paused && win.is_none() {
                    for x in [width - 38., width - 28.] {
                        r.rect(x, 16., 5., 18., WHITE);
                    }
                }
                for (n, car) in cars.iter().enumerate() {
                    r.rect(
                        20.,
                        45. + n as f32 * 5.,
                        (width - 40.) * (car.progress() / t.end()).clamp(0., 1.),
                        3.,
                        if n == 0 { CY } else { PK },
                    );
                }
                let rank = if c.progress() > cars[1 - id].progress()
                    || (c.progress() == cars[1 - id].progress() && id == 0)
                {
                    "1 / 2"
                } else {
                    "2 / 2"
                };
                r.text(width * 0.5 - 23., 17., 2., rank, WHITE);
                if c.boost > 0. || c.timed {
                    r.text(
                        width * 0.5 - 82.,
                        87.,
                        2.5,
                        if c.timed { "LATE JUMP" } else { "OVERDRIVE" },
                        0xffc145,
                    );
                    r.rect(
                        width * 0.5 - 80.,
                        116.,
                        160. * (c.boost / 1.15),
                        3.,
                        0xffc145,
                    );
                }
                let msg = if paused {
                    "PAUSED".into()
                } else if let Some(n) = win {
                    if !split && n == 1 {
                        "CPU WINS".into()
                    } else {
                        format!("P{} WINS", n + 1)
                    }
                } else if time < 0. {
                    format!("{}", (-time).ceil())
                } else if c.wait > 0. {
                    format!("RESET {:.1}", c.wait)
                } else if time < 0.6 {
                    "GO".into()
                } else {
                    String::new()
                };
                if !msg.is_empty() {
                    let x = width * 0.5 - msg.len() as f32 * 17.;
                    r.rect(x - 15., 152., width - 2. * x + 30., 62., 0x08091d);
                    r.text(x, 166., 5., &msg, WHITE);
                }
                if win.is_some() || paused {
                    let size = (width / 520.).min(1.);
                    let x = width * 0.5 - 210. * size;
                    let labels = if win.is_some() {
                        r.rect(x, 225., 420. * size, 44., 0x070914);
                        r.text(
                            x + 15. * size,
                            239.,
                            2. * size,
                            &format!(
                                "Time  {:.2} s       Falls  P1 {}   P2 {}",
                                time, cars[0].falls, cars[1].falls
                            ),
                            WHITE,
                        );
                        ["Rematch", "Next map", "Menu"]
                    } else {
                        ["Resume", "Restart", "Menu"]
                    };
                    for (n, label) in labels.iter().enumerate() {
                        let left = x + n as f32 * 140. * size;
                        r.rect(
                            left,
                            279.,
                            134. * size,
                            52.,
                            if n == 0 { CY } else { 0x070914 },
                        );
                        r.text(
                            left + 14. * size,
                            297.,
                            2.05 * size,
                            label,
                            if n == 0 { 0x070914 } else { WHITE },
                        );
                    }
                }
                if c.wait <= 0. && !c.air && win.is_none() && !paused {
                    if let Some((start, end)) = t.gaps.iter().find(|&&(a, _)| a as f32 > c.p.z) {
                        let d = *start as f32 - c.p.z;
                        if d < 95. {
                            let landing = c.p + c.v * (95. * DT);
                            let (msg, color) = if landing.z >= *end as f32
                                && (landing.x - t.x(landing.z)).abs() < t.width
                                && d <= 22.
                            {
                                if d < 8. {
                                    ("   NOW".to_string(), 0xffc145)
                                } else {
                                    ("  JUMP".to_string(), CY)
                                }
                            } else if c.v.z < (*end - *start) as f32 * 1.26 + 2. {
                                ("SPEED UP".into(), PK)
                            } else {
                                (format!("GAP {:02} M", d as u32), 0xffc145)
                            };
                            r.rect(width / 2. - 98., 615., 196., 38., 0x08091d);
                            r.text(width / 2. - 80., 625., 2.4, &msg, color);
                        }
                    }
                }
                if split {
                    r.rect(0., 0., 3., 720., 0x08091d);
                }
            }
            r.hud(width);
        }
        if preview.is_some() || reel {
            let mut buf = vec![0; (w * h * 3) as usize];
            unsafe {
                r.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                r.gl.read_pixels(
                    0,
                    0,
                    w as i32,
                    h as i32,
                    glow::RGB,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut buf)),
                );
                assert_eq!(r.gl.get_error(), 0);
            }
            if reel {
                use std::io::Write;
                std::io::stdout().lock().write_all(&buf).unwrap();
                if let Some(audio) = recording.as_mut() {
                    use sdl2::audio::AudioCallback;
                    let mut samples = [0f32; 1600];
                    synth.update(&cars[0], true);
                    synth.callback(&mut samples);
                    audio.write_all(bytemuck::cast_slice(&samples)).unwrap();
                }
                frame += 1;
                if frame == 600 {
                    break;
                }
                continue;
            }
            let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
            for row in buf.chunks(w as usize * 3).rev() {
                ppm.extend(row);
            }
            std::fs::write("target/preview.ppm", ppm).unwrap();
            break;
        }
        window.gl_swap_window();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    Ok(())
}

#[test]
fn pointer_actions_on_either_half() {
    for dx in [0, 640] {
        for (x, y, paused, finished, key) in [
            (610, 21, false, false, K::P),
            (184, 305, true, false, K::P),
            (309, 305, true, false, K::R),
            (309, 305, false, true, K::N),
            (462, 305, false, true, K::Escape),
        ] {
            assert_eq!(
                race_click((dx + x, y), (1280, 720), true, paused, finished),
                Some(key)
            );
        }
    }
}
