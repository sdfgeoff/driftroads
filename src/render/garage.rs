use super::*;
use sdl2::{event::Event, keyboard::Keycode as K, mouse::MouseButton};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Mode,
    Map,
    Cars,
    Inspect,
    Controls,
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
const NAMES: [&str; 5] = [
    FASTBACK.name,
    "Longbow",
    "Crossfire",
    "Revenant",
    "Sundowner",
];
const PAINTS: [&str; 4] = ["Factory", "Crimson", "Glacier", "Amber"];
const KEYS: [&str; 4] = [
    "A D   /   W S   /   Space",
    "Left Right   /   Up Down   /   R Shift",
    "J L   /   I K   /   U",
    "Num 4 6   /   8 5   /   0",
];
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
    pub page: Page,
    pub player: usize,
    pub paint: [usize; 4],
    pub model: [usize; 4],
    ready: [bool; 4],
    clock: f32,
    selected: usize,
    dragging: bool,
    pub cockpit: bool,
    console: bool,
    pub doors: [f32; 2],
    pub lamps: f32,
    open: [bool; 2],
    lit: bool,
    azimuth: f32,
    elevation: f32,
    distance: f32,
    look: f32,
}
impl Default for Rig {
    fn default() -> Self {
        Self {
            page: Mode,
            player: 0,
            paint: [0, 1, 2, 3],
            model: [0; 4],
            ready: [false; 4],
            clock: 0.,
            selected: 0,
            dragging: false,
            cockpit: false,
            console: false,
            doors: [0.; 2],
            open: [false; 2],
            lit: true,
            lamps: 1.,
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
        }
    }
    pub fn toggle_lights(&mut self) {
        self.lit = !self.lit;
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
        self.lit = frame >= 250;
        self.open = [(304..428).contains(&frame); 2];
        self.cockpit = (447..570).contains(&frame);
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
            _ => Mode,
        };

        if name == "--front" {
            self.azimuth = 2.49;
        }
        self.console = name == "--console";
        self.cockpit = matches!(name, "--console" | "--interior" | "--driver");
        self.lit = true;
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
        self.cockpit = false;
        self.look = 0.;
        self.dragging = false;
    }
    fn back(&mut self, players: usize, level: usize) {
        self.close();
        (self.page, self.selected) = match self.page {
            Mode => (Mode, 0),
            Controls => (Mode, 4),
            Map => (Mode, players - 1),
            Cars => {
                self.ready = [false; 4];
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
                self.model[id] = cycle(self.model[id], NAMES.len());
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
            4 if self.model[id] == 0 => {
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
                    self.selected = *level;
                }
                4 => {
                    self.page = Controls;
                    self.selected = 0;
                }
                _ => return Action::Quit,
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
                2 => self.lit = !self.lit,
                3 => self.next_camera(),
                _ => self.back(*players, *level),
            },
            _ => self.back(*players, *level),
        }
        Action::None
    }
    fn rows(&self) -> usize {
        match self.page {
            Mode => 6,
            Cars => 0,
            Map => TRACKS.len() + 1,
            Controls => 1,
            Inspect => 5,
        }
    }
    fn bounds(&self, width: f32, n: usize) -> [f32; 4] {
        let left = width.min(1280.) * 0.054;
        let w = 330. * (width / 1180.).clamp(0.70, 1.);
        match self.page {
            Mode => [left, 263. + n as f32 * 64., w, 55.],
            Map => {
                let step = (520. / self.rows() as f32).min(57.);
                [left, 148. + n as f32 * step, w, step - 7.]
            }
            Cars => [left, 304. + n as f32 * 65., w, 56.],
            Inspect => {
                let d = (width / 5.).min(176.);
                [(width - d * 5.) / 2. + d * n as f32, 641., d - 6., 54.]
            }
            Controls => [width / 2. - 110., 611., 220., 55.],
        }
    }
    fn hit(&self, (x, y): (i32, i32), (w, h): (u32, u32)) -> Option<usize> {
        if h == 0 {
            return None;
        }
        let scale = 720. / h as f32;
        (0..self.rows()).find(|&n| {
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
                    for (id, keys) in crate::BINDINGS.iter().take(*players).enumerate() {
                        if let Some(k) = keys.iter().position(|&key| key == code) {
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
                K::Tab => self.selected = (self.selected + 1) % self.rows(),
                K::Up | K::Left if self.page != Inspect => {
                    self.selected = (self.selected + self.rows() - 1) % self.rows()
                }
                K::Down | K::Right if self.page != Inspect => {
                    self.selected = (self.selected + 1) % self.rows()
                }
                K::H => self.lit = !self.lit,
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
        (self.cockpit, self.console) = (!self.console, self.cockpit && !self.console);
        self.look = 0.;
    }
    pub fn orbit(&mut self, yaw: f32, pitch: f32, zoom: f32) {
        if self.page != Inspect {
            return;
        }
        if self.cockpit {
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
        step(&mut self.lamps, self.lit, 2.5);
    }
    pub fn camera(&self, c: &Car, aspect: f32) -> (Vec3, Vec3, Vec3, f32) {
        if self.cockpit {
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
            let target = c.p + Vec3::Y * 0.19;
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
    fn route(&mut self, t: &Track, x: f32, w: f32) {
        // Oblique projection keeps vertical sections visible on the course card.
        let project = |s| {
            let p = t.at(s).p;
            vec3(p.z + 0.22 * p.x, -p.x - 1.6 * p.y, 0.)
        };
        let (lo, hi) = (0..=t.end().ceil() as i32)
            .map(|i| project(i as f32))
            .fold((Vec3::ZERO, Vec3::ZERO), |(a, b), p| (a.min(p), b.max(p)));
        let extent = hi - lo;
        let point = |s| {
            let q = project(s) - (hi + lo) * 0.5;
            vec3(
                x + w * 0.5 + q.x * w / extent.x.max(60.),
                350. + q.y * 258. / extent.y.max(60.),
                0.,
            )
        };
        self.rect(x - 32., 109., w + 64., 486., 0x0a1027);
        for i in 0..=16 {
            self.rect(x + w * i as f32 / 16., 186., 1., 330., 0x192345);
        }
        for i in 0..=8 {
            self.rect(x, 186. + 41. * i as f32, w, 1., 0x192345);
        }
        self.text(x, 137., 3.2, &t.name, WHITE);
        for (r, color) in [(12., 0x113b59), (7., CY), (4., 0x0c2138)] {
            for i in 0..t.end() as i32 {
                let z = i as f32;
                if t.gap(z).is_some() {
                    continue;
                }
                let (a, b) = (point(z), point(z + 1.));
                let edge = |s: f32| {
                    Vec3::Z
                        .cross(point(s + 1.) - point(s - 1.))
                        .normalize_or_zero()
                        * r
                };
                let (d, e) = (edge(z), edge(z + 1.));
                self.quad(a - d, b - e, b + e, a + d, color);
            }
        }
        let mut marker = |s, half_width, color| {
            let center = point(s);
            let tangent = (point(s + 1.) - point(s - 1.)).normalize_or_zero();
            let cross = Vec3::Z.cross(tangent) * 13.;
            let along: Vec3 = tangent * half_width;
            self.quad(
                center - along - cross,
                center + along - cross,
                center + along + cross,
                center - along + cross,
                color,
            );
        };
        for &(a, b) in &t.gaps {
            marker(a, 1.6, GOLD);
            marker(b, 1.6, GOLD);
        }
        for &(s, _) in &t.blocks {
            marker(s, 4., PK);
        }
        for (p, label) in [(point(0.), "Start"), (point(t.end()), "Finish")] {
            self.rect(p.x - 5., p.y - 5., 10., 10., WHITE);
            self.text(p.x - 21., p.y - 32., 1.8, label, WHITE);
        }
        let p = point((self.rig.clock * 0.15).fract() * t.end());
        self.rect(p.x - 4., p.y - 4., 8., 8., WHITE);
        let scale = (w / 450.).min(1.) * 2.2;
        self.text(
            x,
            545.,
            scale,
            &format!("{} m", t.end().round() as i32),
            WHITE,
        );
        self.text(
            x + w * 0.29,
            545.,
            scale,
            &format!(
                "{} gap{}",
                t.gaps.len(),
                if t.gaps.len() == 1 { "" } else { "s" }
            ),
            GOLD,
        );
        self.text(
            x + w * 0.62,
            545.,
            scale,
            &format!("{} barriers", t.blocks.len()),
            PK,
        );
    }
    fn selection(&mut self, width: f32, id: usize, players: usize) {
        let tint = TINT[id];
        let model = self.rig.model[id];
        let ready = self.rig.ready[id];
        self.rect(0., 0., width, 5., tint);
        self.rect(0., 0., 3., 720., 0x080a1a);
        self.text(28., 36., 3., &format!("P{}", id + 1), tint);
        if model != 0 {
            self.text(92., 40., 1.8, "PROTOTYPE", WHITE);
        }
        for (i, label) in [
            NAMES[model],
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
            if i == 4 && model != 0 {
                continue;
            }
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
                    0 => [0x9352dc, 0xec5325, 0xffc600, 0x811754, 0x2977bc][model],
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
        self.center(width / 2., 678., 1.94, KEYS[id], WHITE);
    }
    pub fn center(&mut self, x: f32, y: f32, size: f32, label: &str, col: u32) {
        let w = label
            .bytes()
            .map(|b| self.glyphs[(b - 32) as usize].advance_width + 2.)
            .sum::<f32>()
            * size
            * 10.5
            / 68.;
        self.text(x - w / 2., y, size, label, col);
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
                let x = left + w + 75.;
                self.route(
                    TRACKS.get(selected).unwrap_or(&TRACKS[level]),
                    x,
                    width - x - left - 12.,
                );
            }
            Controls => {
                self.rect(0., 0., width, 720., 0x050715);
                let s = (width / 1140.).min(1.);
                let x = width / 2. - 500. * s;
                self.text(x, 65., 4.6 * s, "CONTROLS", WHITE);
                for (i, row) in [
                    ["Driver", "Steer / Car", "Boost", "Brake", "Jump / Ready"],
                    ["Player 1", "A / D", "W", "S", "Space"],
                    ["Player 2", "Left / Right", "Up", "Down", "Right Shift"],
                    ["Player 3", "J / L", "I", "K", "U"],
                    ["Player 4", "Num 4 / 6", "Num 8", "Num 5", "Num 0"],
                ]
                .iter()
                .enumerate()
                {
                    for (j, label) in row.iter().enumerate() {
                        self.text(
                            x + [0., 192., 448., 620., 813.][j] * s,
                            155. + i as f32 * 53.,
                            2.35 * s,
                            label,
                            if i == 0 {
                                0x8b9abc
                            } else if j == 0 {
                                TINT[i - 1]
                            } else {
                                WHITE
                            },
                        );
                    }
                }
                for (i, label) in [
                    "Choose colour with Boost / Brake. Jump toggles ready.",
                "Pad   D-pad to pick    Stick to steer    RT boost    LT brake    A jump / ready",
                    "P  Pause      C  Camera      H  Lights      M  Sound      Esc  Menu",
                    "Inspect    Drag to orbit    Scroll to zoom    1 / 2  Doors    C  Cabin",
                ]
                .iter()
                .enumerate()
                {
                    self.text(x, 432. + i as f32 * 40., 2.05 * s, label, WHITE);
                }
            }
            Inspect => {}
        }
        for i in 0..self.rig.rows() {
            let [x, y, w, h] = self.rig.bounds(width, i);
            let focus = i == selected;
            let active = page == Inspect
                && [
                    self.rig.open[0],
                    self.rig.open[1],
                    self.rig.lit,
                    self.rig.cockpit,
                    false,
                ][i];
            let label = match page {
                Mode => [
                    "Single player",
                    "2 players",
                    "3 players",
                    "4 players",
                    "Controls",
                    "Quit",
                ][i],
                Map => TRACKS.get(i).map_or("Back", |t| t.name.as_str()),
                Controls => "Back",
                Inspect => [
                    "Left door",
                    "Right door",
                    "Lights",
                    if self.rig.console {
                        "Outside"
                    } else if self.rig.cockpit {
                        "Stereo"
                    } else {
                        "Cabin"
                    },
                    "Back",
                ][i],
                Cars => unreachable!(),
            };
            if focus || page == Inspect {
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
    fn mouse_controls_page_returns_to_mode_select() {
        let mut r = Rig::default();
        let (mut l, mut n) = (0, 1);
        r.navigate(&click(145, 540), (1280, 720), &mut l, &mut n);
        assert_eq!(r.page, Controls);
        r.navigate(&click(640, 635), (1280, 720), &mut l, &mut n);
        assert_eq!(r.page, Mode);
    }
}
