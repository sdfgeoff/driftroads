mod map_list;
use super::*;
use map_list::{MapList, HEIGHT, STEP, TOP, VISIBLE};
use sdl2::{event::Event, keyboard::Keycode as K, mouse::MouseButton};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Mode,
    Map,
    Cars,
    Inspect,
    Controls,
    Settings,
}
use Page::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Start,
    Quit,
}
// Screen-space coordinates, top-left origin. The race, picker and mouse
// hit testing share the same partitions, including odd-sized windows.
pub fn viewport(id: usize, players: usize, (w, h): (u32, u32)) -> [i32; 4] {
    let columns = if players == 1 || (players == 3 && id == 2) {
        1
    } else {
        2
    };
    let rows = if players >= 3 { 2 } else { 1 };
    let x = id as u32 % columns;
    let y = id as u32 / 2;
    let left = w * x / columns;
    let top = h * y / rows;
    [
        left as i32,
        top as i32,
        (w * (x + 1) / columns - left) as i32,
        (h * (y + 1) / rows - top) as i32,
    ]
}
const PAINTS: [&str; 4] = ["Factory", "Crimson", "Glacier", "Amber"];
fn picker(width: f32, i: usize) -> [f32; 4] {
    let w = width.min(660.) - 48.;
    let x = (width - w) / 2.;
    match i {
        0 | 1 => [x, 464. + i as f32 * 60., w, 54.],
        2 => [x, 596., w, 59.],
        3 => [width - 158., 24., 134., 46.],
        _ => [width - 284., 24., 117., 46.],
    }
}
pub struct Rig {
    pub controls: crate::pads::Config,
    pub reflections: bool,
    pub shadows: bool,
    pub page: Page,
    pub player: usize,
    pub paint: [usize; 4],
    pub model: [usize; 4],
    ready: [bool; 4],
    pub(super) clock: f32,
    selected: usize,
    maps: MapList,
    dragging: bool,
    pub cockpit: [bool; 4],
    console: bool,
    pub doors: [f32; 2],
    pub lamps: [f32; 4],
    open: [bool; 2],
    lit: [bool; 4],
    azimuth: f32,
    elevation: f32,
    distance: f32,
    look: f32,
}
impl Default for Rig {
    fn default() -> Self {
        Self {
            controls: Default::default(),
            page: Mode,
            reflections: true,
            shadows: true,
            player: 0,
            paint: [0, 1, 2, 3],
            model: [0; 4],
            ready: [false; 4],
            clock: 0.,
            selected: 0,
            maps: MapList::default(),
            dragging: false,
            cockpit: [false; 4],
            console: false,
            doors: [0.; 2],
            open: [false; 2],
            lit: [true; 4],
            lamps: [1.; 4],
            azimuth: 0.88,
            elevation: 0.27,
            distance: 6.35,
            look: 0.,
        }
    }
}
impl Rig {
    pub fn select_map(&mut self, level: usize) {
        if self.page == Map {
            self.selected = level;
            self.maps.reveal(level, TRACKS.len());
        }
    }
    pub fn toggle_lights(&mut self, id: usize) {
        self.lit[id] ^= true;
    }
    pub fn tour(&mut self, frame: u32) {
        let t = frame as f32 / 30.;
        let ease = |start: f32, end: f32| {
            let f = ((t - start) / (end - start)).clamp(0., 1.);
            f * f * (3. - 2. * f)
        };
        self.page = match frame {
            0..=39 => Mode,
            40..=79 => Map,
            80..=119 => Cars,
            _ => Inspect,
        };
        self.azimuth = 0.88 + 1.75 * ease(4., 8.) + 2.92 * ease(9.5, 14.);
        self.elevation = 0.27 - 0.13 * ease(4., 8.) + 0.31 * ease(9.5, 13.);
        self.distance = 6.35 - 1.1 * ease(6., 8.) + 1.85 * ease(9., 11.);
        self.lit[self.player] = frame >= 250;
        self.open = [(304..428).contains(&frame); 2];
        self.cockpit[self.player] = (447..570).contains(&frame);
        self.console = (515..570).contains(&frame);
        self.look = 0.49 * (ease(15., 17.) - ease(17., 17.16));
        self.advance(1. / 30.);
    }
    pub fn preview(&mut self, name: &str) {
        self.page = match name {
            "--garage" | "--console" | "--interior" | "--front" => Inspect,
            "--map" | "--vertigo" | "--orbital" | "--switchback" | "--barriers" => Map,
            "--cars" | "--cars2" | "--cars3" | "--cars4" => Cars,
            "--controls" => Controls,
            "--settings" => Settings,
            _ => Mode,
        };

        if name == "--front" {
            self.azimuth = 2.49;
        }
        self.console = name == "--console";
        self.cockpit[self.player] = matches!(name, "--console" | "--interior" | "--driver");
        self.lit[self.player] = true;
        self.open = [name == "--garage"; 2];
        self.advance(1.);
    }
    pub fn start(&mut self) {
        self.ready = [false; 4];
        self.page = Mode;
        self.player = 0;
        self.selected = 0;
        self.close();
    }
    fn close(&mut self) {
        self.open = [false; 2];
        self.console = false;
        self.cockpit.fill(false);
        self.look = 0.;
        self.dragging = false;
        self.maps.release();
    }
    fn back(&mut self, players: usize, level: usize) {
        self.close();
        (self.page, self.selected) = match self.page {
            Mode => (Mode, 0),
            Controls => (Mode, 4),
            Settings => (Mode, 5),
            Map => (Mode, players - 1),
            Cars => {
                self.ready = [false; 4];
                self.maps.reveal(level, TRACKS.len());
                (Map, level)
            }
            Inspect => (Cars, 0),
        };
    }
    fn pick(
        &mut self,
        id: usize,
        row: usize,
        forward: bool,
        players: usize,
        level: usize,
    ) -> Action {
        let cycle = |v: usize, n| {
            if forward {
                (v + 1) % n
            } else {
                (v + n - 1) % n
            }
        };
        match row {
            0 => {
                self.model[id] = cycle(self.model[id], CHASSIS.len());
                self.ready[id] = false;
            }
            1 => {
                self.paint[id] = cycle(self.paint[id], PAINTS.len());
                self.ready[id] = false;
            }
            2 => {
                self.ready[id] = !self.ready[id];
                if self.ready[..players].iter().all(|r| *r) {
                    return Action::Start;
                }
            }
            3 => self.back(players, level),
            4 => {
                self.player = id;
                self.page = Inspect;
                self.selected = 0;
            }
            _ => {}
        }
        Action::None
    }
    fn activate(&mut self, level: &mut usize, players: &mut usize) -> Action {
        let n = self.selected;
        match self.page {
            Mode => match n {
                0..=3 => {
                    *players = n + 1;
                    self.page = Map;
                    self.select_map(*level);
                }
                4 => {
                    self.page = Controls;
                    self.selected = 0;
                }
                5 => {
                    self.page = Settings;
                    self.selected = 0;
                }
                _ => return Action::Quit,
            },
            Controls if n != 19 => self.controls.edit(n),
            Settings => match n {
                0 => self.reflections ^= true,
                1 => self.shadows ^= true,
                _ => self.back(*players, *level),
            },
            Map if n < TRACKS.len() => {
                *level = n;
                self.selected = 0;
                self.page = Cars;
                self.player = 0;
                self.ready = [false; 4];
            }
            Inspect => match n {
                0 => self.open[0] = !self.open[0],
                1 => self.open[1] = !self.open[1],
                2 => self.lit[self.player] = !self.lit[self.player],
                3 => self.next_camera(),
                _ => self.back(*players, *level),
            },
            _ => self.back(*players, *level),
        }
        Action::None
    }
    fn rows(&self) -> usize {
        match self.page {
            Mode => {
                if cfg!(target_os = "emscripten") {
                    6
                } else {
                    7
                }
            }
            Settings => 3,
            Cars => 0,
            Map => TRACKS.len() + 1,
            Controls => 20,
            Inspect => 5,
        }
    }
    fn visible_rows(&self) -> impl Iterator<Item = usize> {
        let map = self.page == Map;
        let start = if map { self.maps.first } else { 0 };
        let end = if map {
            (start + VISIBLE).min(TRACKS.len())
        } else {
            self.rows()
        };
        (start..end).chain(map.then(|| TRACKS.len()))
    }
    fn bounds(&self, width: f32, n: usize) -> [f32; 4] {
        let left = width.min(1280.) * 0.054;
        let w = 330. * (width / 1180.).clamp(0.70, 1.);
        match self.page {
            Mode => [left, 263. + n as f32 * 64., w, 55.],
            Map => {
                let y = if n == TRACKS.len() {
                    610.
                } else {
                    TOP + (n as f32 - self.maps.first as f32) * STEP
                };
                [left, y, w, STEP - 7.]
            }
            Cars => [left, 304. + n as f32 * 65., w, 56.],
            Inspect => {
                let d = (width / 5.).min(176.);
                [(width - d * 5.) / 2. + d * n as f32, 641., d - 6., 54.]
            }
            Settings => {
                let w = width.min(520.) - 32.;
                [(width - w) * 0.5, 255. + n as f32 * 78., w, 58.]
            }
            Controls => {
                let scale = (width / 900.).min(1.);
                let center = width / 2.;
                match n {
                    0 | 1 => [
                        center + (-400. + 410. * n as f32) * scale,
                        82.,
                        390. * scale,
                        48.,
                    ],
                    18 => [center - 400. * scale, 611., 208. * scale, 55.],
                    19 => [center - 110. * scale, 611., 220. * scale, 55.],
                    _ => [
                        center + (-132. + 270. * (n % 2) as f32) * scale,
                        183. + (n / 2 - 1) as f32 * 46.,
                        260. * scale,
                        41.,
                    ],
                }
            }
        }
    }
    fn hit(&self, (x, y): (i32, i32), (w, h): (u32, u32)) -> Option<usize> {
        if h == 0 {
            return None;
        }
        let scale = 720. / h as f32;
        self.visible_rows().find(|&n| {
            let [l, t, w, h] = self.bounds(w as f32 * scale, n);
            (l..l + w).contains(&(x as f32 * scale)) && (t..t + h).contains(&(y as f32 * scale))
        })
    }
    pub fn navigate(
        &mut self,
        e: &Event,
        size: (u32, u32),
        level: &mut usize,
        players: &mut usize,
    ) -> Action {
        if self.page == Map && size.1 > 0 && self.scroll_map(e, size) {
            return Action::None;
        }
        if self.page == Cars {
            match *e {
                Event::KeyDown {
                    keycode: Some(K::Escape | K::Backspace),
                    ..
                }
                | Event::MouseButtonDown {
                    mouse_btn: MouseButton::Right,
                    ..
                } => self.back(*players, *level),
                Event::KeyDown {
                    repeat: false,
                    scancode: Some(code),
                    ..
                } => {
                    for id in 0..*players {
                        let keys = self.controls.bindings(id);
                        if let Some(k) = keys[..5].iter().position(|&key| key == code) {
                            return self.pick(id, k / 2, k == 1 || k == 2, *players, *level);
                        }
                    }
                    if *players == 1 {
                        use sdl2::keyboard::Scancode as S;
                        match code {
                            S::Return | S::KpEnter => return self.pick(0, 2, true, 1, *level),
                            S::Left | S::Right => {
                                return self.pick(0, 0, code == S::Right, 1, *level)
                            }
                            S::Up | S::Down => return self.pick(0, 1, code == S::Up, 1, *level),
                            _ => {}
                        }
                    }
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } => {
                    for id in 0..*players {
                        let [l, t, w, h] = viewport(id, *players, size);
                        if !(l..l + w).contains(&x) || !(t..t + h).contains(&y) {
                            continue;
                        }
                        let scale = 720. / h as f32;
                        let (u, v) = ((x - l) as f32 * scale, (y - t) as f32 * scale);
                        for row in 0..5 {
                            let [a, b, c, d] = picker(w as f32 * scale, row);
                            if (a..a + c).contains(&u) && (b..b + d).contains(&v) {
                                return self.pick(id, row, u > a + c / 2., *players, *level);
                            }
                        }
                    }
                }
                Event::Quit { .. } => return Action::Quit,
                _ => {}
            }
            return Action::None;
        }
        match *e {
            Event::Quit { .. } => return Action::Quit,
            Event::MouseMotion { xrel, yrel, .. } if self.dragging => {
                self.orbit(-xrel as f32 * 0.009, yrel as f32 * 0.006, 0.)
            }
            Event::MouseMotion { x, y, .. } => {
                if let Some(i) = self.hit((x, y), size) {
                    self.selected = i;
                }
            }
            Event::MouseButtonDown {
                x,
                y,
                mouse_btn: MouseButton::Left,
                ..
            } => {
                if let Some(i) = self.hit((x, y), size) {
                    self.selected = i;
                    return self.activate(level, players);
                }
                self.dragging = self.page == Inspect;
            }
            Event::MouseButtonUp { .. } => self.dragging = false,
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Right,
                ..
            } => self.back(*players, *level),
            Event::MouseWheel { y, .. } if self.page == Inspect => {
                self.orbit(0., 0., -y as f32 * 0.34)
            }
            Event::MouseWheel { y, .. } => {
                self.selected = (self.selected as i32 - y).rem_euclid(self.rows() as i32) as usize
            }
            Event::KeyDown {
                keycode: Some(k),
                repeat: false,
                ..
            } => match k {
                K::Escape if self.page == Mode => return Action::Quit,
                K::Escape | K::Backspace => self.back(*players, *level),
                K::Return | K::KpEnter => return self.activate(level, players),
                K::Left | K::Right if self.page == Controls => self.selected ^= 1,
                K::Up if self.page == Controls => self.selected = (self.selected + 18) % 20,
                K::Down if self.page == Controls => self.selected = (self.selected + 2) % 20,
                K::Tab => self.selected = (self.selected + 1) % self.rows(),
                K::Up | K::Left if self.page != Inspect => {
                    self.selected = (self.selected + self.rows() - 1) % self.rows()
                }
                K::Down | K::Right if self.page != Inspect => {
                    self.selected = (self.selected + 1) % self.rows()
                }
                K::H => self.lit[self.player] = !self.lit[self.player],
                K::C if self.page == Inspect => self.next_camera(),
                K::Num1 if self.page == Inspect => self.open[0] = !self.open[0],
                K::Num2 if self.page == Inspect => self.open[1] = !self.open[1],
                K::O if self.page == Inspect => self.open = [!self.open.iter().all(|&v| v); 2],
                _ => {}
            },
            _ => {}
        }
        Action::None
    }
    fn next_camera(&mut self) {
        (self.cockpit[self.player], self.console) =
            (!self.console, self.cockpit[self.player] && !self.console);
        self.look = 0.;
    }
    pub fn orbit(&mut self, yaw: f32, pitch: f32, zoom: f32) {
        if self.page != Inspect {
            return;
        }
        if self.cockpit[self.player] {
            self.look = (self.look + yaw).clamp(-1.65, 1.65);
        } else {
            self.azimuth += yaw;
            self.elevation = (self.elevation + pitch).clamp(-0.05, 1.35);
            self.distance = (self.distance + zoom).clamp(3.2, 12.);
        }
    }
    pub fn advance(&mut self, dt: f32) {
        self.clock += dt;
        let step = |value: &mut f32, active: bool, speed: f32| {
            *value = (*value + if active { dt * speed } else { -dt * speed }).clamp(0., 1.);
        };
        for (value, active) in self.doors.iter_mut().zip(self.open) {
            step(value, active, 1.3);
        }
        for (lamp, lit) in self.lamps.iter_mut().zip(self.lit) {
            step(lamp, lit, 2.5);
        }
    }
    pub fn camera(&self, c: &Car, id: usize, aspect: f32) -> (Vec3, Vec3, Vec3, f32) {
        if self.cockpit[id] {
            let base = vehicle::car_matrix(c);
            if self.console {
                let eye = base.transform_point3(vec3(-0.05, 0.46, -0.16));
                let dir = base.transform_vector3(
                    Quat::from_rotation_y(self.look) * vec3(0.065, -0.205, 0.599),
                );
                return (eye, eye + dir, base.transform_vector3(Vec3::Y), 0.67);
            }
            let eye = base.transform_point3(vehicle::EYE);
            let dir =
                base.transform_vector3(Quat::from_rotation_y(self.look) * vec3(0., -0.075, 1.));
            return (eye, eye + dir, base.transform_vector3(Vec3::Y), 1.34);
        }
        let narrow = (1.65 / aspect).max(1.);
        if self.page == Inspect {
            let target = c.p + Vec3::Y * 0.98;
            let dir = vec3(
                self.azimuth.sin() * self.elevation.cos(),
                self.elevation.sin(),
                -self.azimuth.cos() * self.elevation.cos(),
            );
            return (target + dir * self.distance * narrow, target, Vec3::Y, 0.78);
        }
        let angle = 0.78 + 0.55 * (self.clock * 0.48).sin();
        let dir = vec3(angle.sin(), 0., -angle.cos());
        let right = vec3(angle.cos(), 0., angle.sin());
        if self.page == Cars {
            let target = c.p - Vec3::Y * 0.22;
            return (
                target + dir * (7.7 * (1.05 / aspect).max(1.)) + Vec3::Y * 2.72,
                target,
                Vec3::Y,
                0.78,
            );
        }
        let eye = c.p + dir * 7.6 * narrow + Vec3::Y * 2.7;
        let target = c.p - right * 1.93 + Vec3::Y * 1.15;
        (eye, target, Vec3::Y, 0.75)
    }
}

impl Render {
    fn selection(&mut self, width: f32, id: usize, players: usize) {
        let tint = TINT[id];
        let model = self.rig.model[id];
        let ready = self.rig.ready[id];
        self.rect(0., 0., width, 5., tint);
        self.rect(0., 0., 3., 720., 0x080a1a);
        self.text(28., 36., 3., &format!("P{}", id + 1), tint);
        let chassis = &CHASSIS[model];
        let [left, _, span, _] = picker(width, 0);
        let size = (span / 550.).min(1.);
        self.rect(left, 390., span, 68., 0x090d23);
        for (i, (title, value)) in [
            ("SPEED", format!("{:.0} km/h", chassis.throttle_speed * 3.6)),
            ("GRIP", format!("{:.1}", chassis.grip)),
            ("OVERDRIVE", format!("{:.2} s", chassis.duration)),
            ("MULTIPLIER", format!("{:.2}x", chassis.multiplier)),
        ]
        .into_iter()
        .enumerate()
        {
            let cx = left + span * (i as f32 + 0.5) / 4.;
            self.center(cx, 400., 1.65 * size, title, 0x9aacca);
            self.center(cx, 424., 2.35 * size, &value, tint);
        }
        for (i, label) in [
            chassis.name,
            PAINTS[self.rig.paint[id]],
            if players == 1 {
                "Start race"
            } else if ready {
                "Ready  /  Undo"
            } else {
                "Ready"
            },
            "Back",
            "Inspect",
        ]
        .iter()
        .enumerate()
        {
            let [x, y, w, h] = picker(width, i);
            let active = i == 2;
            self.rect(
                x,
                y,
                w,
                h,
                if active {
                    if ready {
                        0x95ff87
                    } else {
                        tint
                    }
                } else {
                    0x090d23
                },
            );
            let size = if i < 3 { 2.85 } else { 2.1 };
            self.center(
                x + w / 2.,
                y + h / 2. - size * 4.,
                size,
                label,
                if active { 0x050718 } else { WHITE },
            );
            if i == 1 {
                let color = match self.rig.paint[id] {
                    0 => vehicle::ASSETS[model].paint,
                    1 => 0xff235b,
                    2 => 0x9cdfff,
                    _ => 0xffab23,
                };
                self.rect(x + 58., y + 15., 24., 24., color);
            }
            if i < 2 {
                self.text(x + 19., y + 15., 3., "<", tint);
                self.text(x + w - 36., y + 15., 3., ">", tint);
            }
        }
        let keys = self.rig.controls.bindings(id).map(|s| s.name());
        let hint = format!(
            "{} {}   /   {} {}   /   {}",
            keys[0], keys[1], keys[2], keys[3], keys[4]
        );
        self.center(
            width / 2.,
            678.,
            1.94f32.min((width - 36.) / self.text_width(&hint, 1.)),
            &hint,
            WHITE,
        );
    }
    pub fn center(&mut self, x: f32, y: f32, size: f32, label: &str, col: u32) {
        let w = self.text_width(label, size);
        self.text(x - w / 2., y, size, label, col);
    }
    pub(super) fn text_width(&self, label: &str, size: f32) -> f32 {
        label
            .bytes()
            .map(|b| self.glyphs[(b.clamp(32, 126) - 32) as usize].advance_width + 2.)
            .sum::<f32>()
            * size
            * 10.5
            / 68.
    }
    pub fn menu(&mut self, width: f32, level: usize, players: usize, id: usize) {
        let [left, _, w, _] = self.rig.bounds(width, 0);
        let page = self.rig.page;
        let selected = self.rig.selected;
        match page {
            Cars => {
                self.selection(width, id, players);
                return;
            }
            Mode => {
                self.rect(0., 0., left + w + 230., 720., 0x050715);
                self.uv(-7., 0., 1., 1.);
                for i in 0..3 {
                    let a = vec3(left + 9. + i as f32 * 21., 115., 0.);
                    let b = a + Vec3::X * 15.;
                    let d = vec3(-11., 26., 0.);
                    self.quad(a, b, b + d, a + d, if i == 2 { PK } else { CY });
                }
                self.text(left - 4., 164., 7.1 * w / 330., "DRIFTROADS", WHITE);
            }
            Map => {
                self.rect(0., 0., width, 720., 0x050715);
                self.text(left, 80., 4.5 * w / 330., "SELECT MAP", WHITE);
                if let Some((top, h)) = self.rig.maps.thumb(TRACKS.len()) {
                    self.rect(left + w + 16., TOP, 6., HEIGHT, 0x1a2a45);
                    self.rect(left + w + 15., top, 8., h, CY);
                    let first = self.rig.maps.first;
                    self.text(
                        left + w - 112.,
                        626.,
                        1.65,
                        &format!("{}-{} / {}", first + 1, first + VISIBLE, TRACKS.len()),
                        if selected == TRACKS.len() {
                            0x061125
                        } else {
                            0x95adc9
                        },
                    );
                }
                let x = left + w + 75.;
                self.route(
                    TRACKS.get(selected).unwrap_or(&TRACKS[level]),
                    x,
                    width - x - left - 12.,
                    width,
                );
            }
            Settings => {
                self.rect(0., 0., width, 720., 0x050715);
                self.text(left, 152., 4.5 * (w / 440.).min(1.), "SETTINGS", WHITE);
            }
            Controls => {
                self.rect(0., 0., width, 720., 0x050715);
                let s = (width / 900.).min(1.);
                let x = width / 2. - 400. * s;
                let tint = TINT[self.rig.controls.seat];
                self.text(x, 26., 4. * s, "CONTROLS", WHITE);
                let cfg = &self.rig.controls;
                let count = cfg.connected.iter().filter(|&&b| b).count();
                self.text(
                    x + 410. * s,
                    40.,
                    2. * s,
                    &format!("GAMEPADS CONNECTED   {count}"),
                    tint,
                );
                for (i, txt) in ["ACTION", "KEYBOARD", "GAMEPAD"].iter().enumerate() {
                    self.text(x + 268. * i as f32 * s, 149., 2. * s, txt, 0x91a4c8);
                }
                for (i, txt) in crate::pads::ACTIONS.iter().enumerate() {
                    self.text(x, 194. + 46. * i as f32, 2.25 * s, txt, WHITE);
                }
                for n in 0..20 {
                    let [a, b, w, h] = self.rig.bounds(width, n);
                    let focus = selected == n;
                    let label = self.rig.controls.label(n);
                    self.rect(a, b, w, h, if focus { tint } else { 0x101930 });
                    let size = (2.3 * s).min((w - 24. * s) / self.text_width(&label, 1.).max(1.));
                    self.center(
                        a + w / 2.,
                        b + h / 2. - size * 4.,
                        size,
                        &label,
                        if focus { 0x050715 } else { WHITE },
                    );
                }
                let cfg = &self.rig.controls;
                let hint = if !cfg.status.is_empty() {
                    &cfg.status
                } else if cfg.capture.is_some() {
                    "Esc or pad Back cancels"
                } else {
                    "Select a binding, then press its new key, button or trigger. Used inputs swap."
                };
                let hint = hint.to_owned();
                self.center(width / 2., 566., 1.96 * s, &hint, tint);
                self.center(
                    width / 2.,
                    686.,
                    1.8 * s,
                    "Left stick steers     /     P  Pause     /     M  Sound     /     Esc  Menu",
                    0x99acca,
                );
                return;
            }
            Inspect => {}
        }
        for i in self.rig.visible_rows() {
            let [x, y, w, h] = self.rig.bounds(width, i);
            let focus = i == selected;
            let active = page == Inspect
                && [
                    self.rig.open[0],
                    self.rig.open[1],
                    self.rig.lit[id],
                    self.rig.cockpit[id],
                    false,
                ][i];
            let label = match page {
                Mode => [
                    "Single player",
                    "2 players",
                    "3 players",
                    "4 players",
                    "Controls",
                    "Settings",
                    "Quit",
                ][i],
                Map => TRACKS.get(i).map_or("Back", |t| t.name.as_str()),
                Controls => "Back",
                Settings => [
                    if self.rig.reflections {
                        "Reflections   /   Dynamic"
                    } else {
                        "Reflections   /   Sky only"
                    },
                    if self.rig.shadows {
                        "Shadows   /   On"
                    } else {
                        "Shadows   /   Off"
                    },
                    "Back",
                ][i],
                Inspect => [
                    "Left door",
                    "Right door",
                    "Lights",
                    if self.rig.console {
                        "Outside"
                    } else if self.rig.cockpit[id] {
                        "Stereo"
                    } else {
                        "Cabin"
                    },
                    "Back",
                ][i],
                Cars => unreachable!(),
            };
            if focus || page == Inspect || page == Settings {
                let a = vec3(x + 6., y, 0.);
                let b = a + Vec3::X * (w - 6.);
                let d = vec3(-9., h, 0.);
                self.quad(a, b, b + d, a + d, if focus { CY } else { 0x0a1022 });
            }
            if active {
                self.rect(x + 5., y + h - 5., w - 12., 4., PK);
            }
            let size = if page == Inspect {
                (w / 78.).min(2.25)
            } else {
                (w / 113.).min(2.8)
            };
            let size = size.min((w - 38.) / self.text_width(label, 1.));
            self.text(
                x + 20.,
                y + h / 2. - size * 4.,
                size,
                label,
                if focus { 0x061125 } else { WHITE },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdl2::keyboard::Mod;
    fn click(x: i32, y: i32) -> Event {
        Event::MouseButtonDown {
            timestamp: 0,
            window_id: 1,
            which: 0,
            mouse_btn: MouseButton::Left,
            clicks: 1,
            x,
            y,
        }
    }
    fn press(id: usize, key: usize) -> Event {
        Event::KeyDown {
            timestamp: 0,
            window_id: 1,
            keycode: None,
            scancode: Some(crate::BINDINGS[id][key]),
            keymod: Mod::NOMOD,
            repeat: false,
        }
    }
    #[test]
    fn scrolled_map_clicks_and_back_follow_the_visible_rows() {
        let mut r = Rig::default();
        r.preview("--map");
        let (mut level, mut players) = (0, 1);
        let key = |key| Event::KeyDown {
            timestamp: 0,
            window_id: 1,
            keycode: Some(key),
            scancode: None,
            keymod: Mod::NOMOD,
            repeat: false,
        };
        let last = TRACKS.len() - 1;
        let size = (640, 360);
        for (k, index) in [
            (K::End, last),
            (K::Home, 0),
            (K::PageDown, VISIBLE.min(last)),
            (K::End, last),
        ] {
            r.navigate(&key(k), size, &mut level, &mut players);
            assert_eq!(r.selected, index);
            assert!(r.visible_rows().any(|i| i == index));
        }
        let y = (TOP + (VISIBLE.min(TRACKS.len()) - 1) as f32 * STEP + 20.) as i32 / 2;
        r.navigate(&click(75, y), size, &mut level, &mut players);
        assert_eq!((r.page, level), (Cars, last));
        r.navigate(&key(K::Escape), size, &mut level, &mut players);
        assert_eq!((r.page, r.selected), (Map, last));
        assert_eq!(r.hit((75, y), size), Some(last));
        r.navigate(&click(75, 315), size, &mut level, &mut players);
        assert_eq!(r.page, Mode);
    }
    #[test]
    fn concurrent_picks_and_ready_gate() {
        let mut rig = Rig::default();
        let (mut level, mut players) = (0, 1);
        let mut send = |e| rig.navigate(&e, (1280, 720), &mut level, &mut players);
        send(click(150, 480));
        send(click(150, 430));
        for id in 0..4 {
            for _ in 0..=id {
                send(press(id, 1));
            }
            send(press(id, 2));
        }
        assert_eq!(send(press(3, 4)), Action::None);
        send(press(3, 3)); // A colour change cancels readiness.
        for id in 0..3 {
            assert_eq!(send(press(id, 4)), Action::None);
        }
        assert_eq!(send(press(3, 4)), Action::Start);
        assert_eq!((level, players), (5, 4));
        assert_eq!(rig.model, [1, 2, 3, 4]);
        assert_eq!(rig.paint, [1, 2, 3, 3]);
    }
    #[test]
    fn mouse_selects_in_every_view_and_returns_from_inspection() {
        for count in 1..=4 {
            let mut players = count;
            let mut r = Rig::default();
            r.preview("--cars");
            let mut level = 0;
            let size = (1279, 719);
            for id in 0..count {
                let [x, y, w, h] = viewport(id, players, size);
                let right = x + w / 2 + 40;
                let mut send = |e| r.navigate(&e, size, &mut level, &mut players);
                send(click(
                    x + w - 110 * h / 720 - 90 * h / 720,
                    y + 40 * h / 720,
                ));
                send(click(1040, 665));
                send(click(right, y + 490 * h / 720));
                send(click(right, y + 550 * h / 720));
                assert_eq!(r.page, Cars);
                assert_eq!(r.model[id], 1);
                assert_eq!(r.paint[id], (id + 1) % 4);
            }
        }
    }
    #[test]
    fn settings_stay_independent_across_race_start() {
        let mut r = Rig::default();
        let (mut l, mut n) = (0, 1);
        for (x, y) in [(145, 600), (640, 280)] {
            r.navigate(&click(x, y), (1280, 720), &mut l, &mut n);
        }
        assert_eq!(r.page, Settings);
        assert!(!r.reflections && r.shadows);
        r.navigate(&click(640, 350), (1280, 720), &mut l, &mut n);
        r.start();
        assert!(!r.shadows && !r.reflections);
    }
    #[test]
    fn mouse_controls_page_returns_to_mode_select() {
        let mut r = Rig::default();
        let (mut l, mut n) = (0, 1);
        r.navigate(&click(145, 540), (1280, 720), &mut l, &mut n);
        assert_eq!(r.page, Controls);
        r.navigate(&click(640, 635), (1280, 720), &mut l, &mut n);
        assert_eq!(r.page, Mode);
    }
}
