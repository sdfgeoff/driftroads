mod audio;
mod pads;
mod race;
mod render;
mod track;
use glow::HasContext;
use race::*;
use render::*;
use sdl2::{
    event::Event,
    keyboard::{Keycode as K, Scancode as S},
    video::GLProfile,
};
use std::time::Instant;

const BINDINGS: [[S; 5]; 4] = [
    [S::A, S::D, S::W, S::S, S::Space],
    [S::Left, S::Right, S::Up, S::Down, S::RShift],
    [S::J, S::L, S::I, S::K, S::U],
    [S::Kp4, S::Kp6, S::Kp8, S::Kp5, S::Kp0],
];
fn grid(players: usize) -> Vec<Car> {
    let count = players.max(2);
    (0..count)
        .map(|i| Car::new((i as f32 - (count - 1) as f32 * 0.5) * 3.6))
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
    let demo = std::env::args().find_map(|a| match a.as_str() {
        "--orbit-reel" => Some("ORBITAL"),
        "--vertigo-reel" => Some("VERTIGO"),
        _ => None,
    });
    let reel = demo.is_some() || tour || std::env::args().any(|a| a == "--reel");
    let mut frame = 0;
    let mut result_frames = 0;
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
    let mut pads = pads::Pads::new(&sdl);
    let mut events = sdl.event_pump()?;
    let mut cars = grid(4);
    let mut level = 0;
    let mut players = 1;
    let mut menu = true;
    let mut paused = false;
    let mut time = -3.;
    let mut finished = false;
    let mut last = Instant::now();
    let mut acc = 0.;
    let mut steering = [0f32; 4];
    let preview = std::env::args().nth(1).filter(|v| {
        matches!(
            v.as_str(),
            "--menu"
                | "--map"
                | "--vertigo"
                | "--orbital"
                | "--loop"
                | "--inverted"
                | "--climb"
                | "--cars"
                | "--cars2"
                | "--cars3"
                | "--cars4"
                | "--four"
                | "--three"
                | "--switchback"
                | "--barriers"
                | "--results"
                | "--waiting"
                | "--obstacle"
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
        players = match name {
            "--split" | "--cars2" => 2,
            "--cars3" | "--three" => 3,
            "--cars4" | "--four" | "--waiting" | "--results" => 4,
            _ => 1,
        };
        if players >= 3 {
            r.rig.model = [0, 1, 2, 4];
            r.rig.paint = [0; 4];
        }
        menu = !matches!(
            name,
            "--driver"
                | "--solo"
                | "--split"
                | "--gap"
                | "--four"
                | "--three"
                | "--waiting"
                | "--results"
                | "--obstacle"
                | "--loop"
                | "--inverted"
                | "--climb"
        );
        level = match name {
            "--switchback" => 5,
            "--vertigo" => 8,
            "--orbital" | "--loop" | "--inverted" | "--climb" => 7,
            "--barriers" | "--obstacle" => 6,
            _ => 0,
        };
        r.rig.select_map(level);
        time = 2.;
        if !menu {
            cars = grid(players);
            let start = match name {
                "--gap" => 479.,
                "--loop" => 50.,
                "--inverted" => 313.,
                "--climb" => 215.,
                "--obstacle" => 105.,
                _ => 102.,
            };
            let track = &TRACKS[level];
            for car in &mut cars {
                car.place(track, start, car.p.x);
                car.v = car.road.forward() * 61.;
            }
            for _ in 0..93 {
                let keys: Vec<_> = cars.iter().map(|c| c.ai(track)).collect();
                tick(&mut cars, track, keys);
            }
            time = cars[0].distance / 38.;
            if matches!(name, "--waiting" | "--results") {
                finished = name == "--results";
                for (i, c) in cars.iter_mut().enumerate() {
                    if i == 0 || finished {
                        c.finish = Some(17.2 + i as f32 * 0.65);
                        c.place(track, track.end(), 0.);
                        c.v = glam::Vec3::ZERO;
                        c.trail.clear();
                    }
                }
            }
        }
    }
    if reel {
        cars = grid(1);
        if let Some(name) = demo {
            level = TRACKS.iter().position(|t| t.name == name).unwrap();
        }
        menu = tour;
        time = 0.;
    }
    'game: loop {
        for e in events.poll_iter() {
            let e = pads.translate(e, players, menu.then_some(r.rig.page), finished);
            if menu {
                match r.rig.navigate(&e, window.size(), &mut level, &mut players) {
                    Action::Quit => break 'game,
                    Action::None => continue,
                    Action::Start => {
                        r.rig.start();
                        menu = false;
                        paused = false;
                        cars = grid(players);
                        steering = [0.; 4];
                        time = -3.;
                        finished = false;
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
                    let Some(k) = race_click((x, y), (w, h), players, paused, finished) else {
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
                    cars = grid(4);
                    steering = [0.; 4];
                }
                K::H => r.rig.toggle_lights(),
                K::C => r.rig.cockpit = !r.rig.cockpit,
                K::M => muted = !muted,

                K::P if !menu && !finished => paused = !paused,
                K::N if !menu && finished => {
                    level = (level + 1) % TRACKS.len();
                    cars = grid(players);
                    steering = [0.; 4];
                    time = -3.;
                    finished = false;
                }
                K::R if paused || finished => {
                    r.rig.start();
                    menu = false;
                    paused = false;
                    cars = grid(players);
                    steering = [0.; 4];
                    time = -3.;
                    finished = false;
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
                let mut k = c.pilot(t, -2.2);
                if demo.is_none() {
                    k.gas = time < 1.6 || c.distance > 270.;
                    k.brake = (1.76..2.38).contains(&time);
                    if (1.6..1.76).contains(&time) {
                        k.steer = -0.87;
                    }
                }
                let k2 = cars[1].ai(t);
                tick(&mut cars, t, [k, k2]);
                finished = cars.iter().all(|car| car.finish.is_some());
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
            if !menu && !paused && !finished {
                time += DT;
                if time >= 0. {
                    let mut controls = [Input::default(); 4];
                    if players == 1 {
                        controls[1] = cars[1].ai(t);
                    }
                    for i in 0..players {
                        let [l, r, g, b, j] = BINDINGS[i];
                        controls[i] = input(l, r, g, b, j);
                        let direction = controls[i].steer;
                        steering[i] = if direction == 0. {
                            0.
                        } else if steering[i] * direction <= 0. {
                            direction * 0.37
                        } else {
                            direction * (steering[i].abs() + DT * 2.8).min(1.)
                        };
                        controls[i].steer = steering[i];
                        pads.inputs(players, i, &mut controls[i]);
                    }
                    let n = cars.len();
                    tick(&mut cars, t, &controls[..n]);
                    finished = cars.iter().all(|c| c.finish.is_some());
                }
            }
        }
        if let Some(m) = motor.as_mut() {
            m.lock().update(
                &cars[0],
                !muted && !menu && !paused && cars[0].finish.is_none() && time >= 0.,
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
        let count = if (menu && r.rig.page != Page::Cars) || (!menu && (paused || finished)) {
            1
        } else {
            players
        };
        let order = standings(&cars);
        for i in 0..count {
            let id = if menu && r.rig.page == Page::Inspect {
                r.rig.player
            } else if !menu && finished {
                order[0]
            } else {
                i
            };
            let [x, y, vw, vh] = viewport(i, count, (w, h));
            let width = 720. * vw as f32 / vh as f32;
            let bottom = h as i32 - y - vh;
            if menu && matches!(r.rig.page, Page::Map | Page::Controls) {
                unsafe {
                    r.gl.viewport(x, bottom, vw, vh);
                }
            } else {
                r.view([x, bottom, vw, vh], t, &cars, id, menu);
            }
            if menu {
                r.menu(width, level, players, id);
            } else {
                let c = &cars[id];
                if !paused && !finished && (!r.rig.cockpit || r.rig.model[id] != 0 || c.wait > 0.) {
                    r.gauge(width, c);
                }
                let tint = TINT[id];
                r.rect(0., 0., width, 61., 0x07081a);
                r.rect(20., 48., width - 40., 2., 0x313052);
                r.text(20., 16., 2.4, &format!("P{}   {}", id + 1, t.name), tint);
                r.text(
                    width - 158.,
                    16.,
                    2.4,
                    &format!("{:06.2}", c.finish.unwrap_or(time).max(0.)),
                    WHITE,
                );
                if !paused && !finished {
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
                        TINT[n],
                    );
                }
                let rank = order.iter().position(|&n| n == id).unwrap() + 1;
                r.center(
                    width / 2.,
                    17.,
                    2.,
                    &format!("{} / {}", rank, cars.len()),
                    WHITE,
                );
                if !paused && !finished && (c.boost > 0. || c.timed) {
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
                if paused || finished {
                    r.rect(0., 0., width, 720., 0x06091b);
                    r.uv_overlay();
                }
                let msg = if paused {
                    "PAUSED".into()
                } else if finished {
                    if players == 1 && order[0] == 1 {
                        "CPU WINS".into()
                    } else {
                        format!("P{} WINS", order[0] + 1)
                    }
                } else if c.finish.is_some() {
                    format!("FINISHED  #{}", rank)
                } else if time < 0. {
                    format!("{}", (-time).ceil())
                } else if c.yaw.cos() < -0.1 && c.wait <= 0. {
                    "WRONG WAY".into()
                } else if time < 0.6 {
                    "GO".into()
                } else {
                    String::new()
                };
                if !msg.is_empty() {
                    let size = (width / 100.).min(4.5);
                    r.rect(width / 2. - 190., 152., 380., 62., 0x08091d);
                    r.center(width / 2., 166., size, &msg, WHITE);
                }
                if finished || paused {
                    let size = (width / 520.).min(1.);
                    let x = width * 0.5 - 210. * size;
                    let labels = if finished {
                        for (place, &n) in order.iter().enumerate() {
                            let y = 345. + place as f32 * 42.;
                            let who = if players == 1 && n == 1 {
                                "CPU".into()
                            } else {
                                format!("P{}", n + 1)
                            };
                            r.rect(x, y, 414. * size, 39., 0x070914);
                            r.text(
                                x + 18. * size,
                                y + 11.,
                                2.1 * size,
                                &format!("{}     {}", place + 1, who),
                                TINT[n],
                            );
                            r.text(
                                x + 263. * size,
                                y + 11.,
                                2.1 * size,
                                &format!("{:.3} s", cars[n].finish.unwrap()),
                                WHITE,
                            );
                        }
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
                if c.wait <= 0. && !c.air && c.finish.is_none() && !paused {
                    if let Some((start, end)) = t.gaps.iter().find(|&&(a, _)| a > c.distance) {
                        let d = *start - c.distance;
                        if d < 95. {
                            let landing = c.p + c.v * (95. * DT);
                            let projected = t.project(landing, c.distance, 90.);
                            let (msg, color) = if projected >= *end
                                && t.at(projected).local(landing).x.abs() < t.width
                                && d <= 22.
                            {
                                if d < 8. {
                                    ("   NOW".to_string(), 0xffc145)
                                } else {
                                    ("  JUMP".to_string(), CY)
                                }
                            } else if c.v.dot(c.road.forward()) < (*end - *start) * 1.26 + 2. {
                                ("SPEED UP".into(), PK)
                            } else {
                                (format!("GAP {:02} M", d as u32), 0xffc145)
                            };
                            r.rect(width / 2. - 98., 615., 196., 38., 0x08091d);
                            r.text(width / 2. - 80., 625., 2.4, &msg, color);
                        }
                    }
                }
                if count > 1 {
                    r.rect(0., 0., width, 3., 0x08091d);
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
                    synth.update(&cars[0], !finished);
                    synth.callback(&mut samples);
                    audio.write_all(bytemuck::cast_slice(&samples)).unwrap();
                }
                frame += 1;
                if finished {
                    result_frames += 1;
                }
                if (demo.is_none() && frame == 600)
                    || (demo.is_some() && (result_frames >= 60 || frame >= 2400))
                {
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
            race_click((640, 305), (1280, 720), n, false, true),
            Some(K::N)
        );
        assert_eq!(
            race_click((640, 305), (1280, 720), n, true, false),
            Some(K::R)
        );
    }
}
