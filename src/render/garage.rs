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
pub struct Rig {
    pub page: Page,
    pub player: usize,
    pub paint: [usize; 2],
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
            paint: [0, 1],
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
            "--map" => Map,
            "--cars" => Cars,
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
    fn back(&mut self, split: bool, level: usize) {
        self.close();
        (self.page, self.selected) = match self.page {
            Mode => (Mode, 0),
            Controls => (Mode, 2),
            Map => (Mode, split as usize),
            Cars if self.player == 1 => {
                self.player = 0;
                (Cars, 0)
            }
            Cars => (Map, level),
            Inspect => (Cars, 2),
        };
    }
    fn activate(&mut self, level: &mut usize, split: &mut bool) -> Action {
        let n = self.selected;
        match self.page {
            Mode => match n {
                0 | 1 => {
                    *split = n == 1;
                    self.page = Map;
                    self.selected = *level;
                }
                2 => {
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
            }
            Cars => match n {
                0 if *split && self.player == 0 => self.player = 1,
                0 => return Action::Start,
                1 => self.cycle_paint(1),
                2 => {
                    self.page = Inspect;
                    self.selected = 0;
                }
                _ => self.back(*split, *level),
            },
            Inspect => match n {
                0 => self.open[0] = !self.open[0],
                1 => self.open[1] = !self.open[1],
                2 => self.lit = !self.lit,
                3 => self.next_camera(),
                _ => self.back(*split, *level),
            },
            _ => self.back(*split, *level),
        }
        Action::None
    }
    fn cycle_paint(&mut self, step: usize) {
        self.paint[self.player] = (self.paint[self.player] + step) % PAINTS.len();
    }
    fn rows(&self) -> usize {
        match self.page {
            Mode | Cars => 4,
            Map => TRACKS.len() + 1,
            Controls => 1,
            Inspect => 5,
        }
    }
    fn bounds(&self, width: f32, n: usize) -> [f32; 4] {
        let left = width.min(1280.) * 0.054;
        let w = 330. * (width / 1180.).clamp(0.70, 1.);
        match self.page {
            Mode => [left, 284. + n as f32 * 72., w, 61.],
            Map => [left, 163. + n as f32 * 60., w, 52.],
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
        split: &mut bool,
    ) -> Action {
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
                    if self.page == Cars && i == 1 {
                        let width = 720. * size.0 as f32 / size.1 as f32;
                        let [l, _, w, _] = self.bounds(width, i);
                        let delta = l + w - 720. * x as f32 / size.1 as f32;
                        if (31.0..67.).contains(&delta) {
                            self.cycle_paint(PAINTS.len() - 1);
                            return Action::None;
                        }
                    }
                    return self.activate(level, split);
                }
                self.dragging = self.page == Inspect;
            }
            Event::MouseButtonUp { .. } => self.dragging = false,
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Right,
                ..
            } => self.back(*split, *level),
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
                K::Escape | K::Backspace => self.back(*split, *level),
                K::Return | K::KpEnter => return self.activate(level, split),
                K::Tab => self.selected = (self.selected + 1) % self.rows(),
                K::Left | K::Right if self.page == Cars => {
                    self.cycle_paint(if k == K::Left { PAINTS.len() - 1 } else { 1 })
                }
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
        let eye = c.p + vec3(4.9, 2.55, -5.7) * narrow;
        let target = c.p + vec3(-1.41, 1.15, -1.19);
        (eye, target, Vec3::Y, 0.75)
    }
}

impl Render {
    fn route(&mut self, t: &Track, x: f32, y: f32, w: f32) {
        let point = |z: f32| vec3(x + z * w / t.end(), y - t.x(z) * 0.72, 0.);
        for i in 0..(t.end() as i32 / 4) {
            let z = (i * 4) as f32;
            if t.gap(z + 2.).is_some() {
                continue;
            }
            let a = point(z);
            let b = point(z + 4.);
            let d = Vec3::Y * 2.1;
            self.quad(a - d, b - d, b + d, a + d, CY);
        }
        for &(start, end) in t.gaps {
            for z in [start, end] {
                let p = point(z as f32);
                self.rect(p.x - 1., p.y - 6., 2., 12., GOLD);
            }
        }
        self.rect(x - 3., y - 5., 7., 10., WHITE);
        self.rect(x + w - 3., y - 5., 7., 10., PK);
    }
    pub fn menu(&mut self, width: f32, level: usize, split: bool) {
        let [left, _, w, _] = self.rig.bounds(width, 0);
        let scale = w / 330.;
        let page = self.rig.page;
        let selected = self.rig.selected;
        if !matches!(page, Controls | Inspect) {
            self.rect(0., 0., left + w + 230., 720., 0x050715);
            self.uv(-7., 0., 1., 1.);
        }
        match page {
            Mode => {
                for i in 0..3 {
                    let a = vec3(left + 9. + i as f32 * 21., 145., 0.);
                    let b = a + Vec3::X * 15.;
                    self.quad(
                        a,
                        b,
                        b + vec3(-11., 26., 0.),
                        a + vec3(-11., 26., 0.),
                        if i == 2 { PK } else { CY },
                    );
                }
                self.text(left - 4., 191., 7.1 * scale, "DRIFTROADS", WHITE);
            }
            Map => {
                self.text(left, 80., 4.5 * scale, "SELECT MAP", WHITE);
                let t = &TRACKS[if selected < TRACKS.len() {
                    selected
                } else {
                    level
                }];
                self.route(t, left + 3., 568., w - 6.);
                self.text(
                    left,
                    633.,
                    1.9 * scale,
                    &format!(
                        "{} M     {} GAPS     {} M WIDE",
                        t.end() as u32,
                        t.gaps.len(),
                        t.width as u32 * 2
                    ),
                    WHITE,
                );
            }
            Cars => {
                self.text(
                    left,
                    169.,
                    2.3 * scale,
                    if self.rig.player == 0 {
                        "PLAYER 1"
                    } else {
                        "PLAYER 2"
                    },
                    if self.rig.player == 0 { CY } else { PK },
                );
                self.text(left, 214., 4. * scale, FASTBACK.name, WHITE);
            }
            Controls => {
                let x = width / 2.;
                let s = (width / 990.).min(1.);
                self.rect(0., 0., width, 720., 0x050715);
                self.text(x - 366. * s, 77., 4.6 * s, "CONTROLS", WHITE);
                for (column, rows) in [
                    [
                        ("PLAYER 1", ""),
                        ("Steer", "A / D"),
                        ("Boost", "W"),
                        ("Brake", "S"),
                        ("Jump", "Space"),
                    ],
                    [
                        ("PLAYER 2", ""),
                        ("Steer", "Left / Right"),
                        ("Boost", "Up"),
                        ("Brake", "Down"),
                        ("Jump", "Right Shift"),
                    ],
                    [
                        ("RACE", ""),
                        ("Camera", "C"),
                        ("Lights", "H"),
                        ("Pause", "P"),
                        ("Restart", "R"),
                    ],
                    [
                        ("INSPECT", ""),
                        ("Orbit", "Drag"),
                        ("Zoom", "Scroll"),
                        ("Doors", "1 / 2"),
                        ("Cabin", "C"),
                    ],
                ]
                .iter()
                .enumerate()
                {
                    let l = x - 366. * s + (column % 2) as f32 * 405. * s;
                    let y = 167. + (column / 2) as f32 * 202.;
                    for (i, (label, key)) in rows.iter().enumerate() {
                        self.text(
                            l,
                            y + i as f32 * 34.,
                            2.25 * s,
                            label,
                            if i == 0 {
                                if column == 1 {
                                    PK
                                } else {
                                    CY
                                }
                            } else {
                                0xb3c1d8
                            },
                        );
                        self.text(l + 168. * s, y + i as f32 * 34., 2.25 * s, key, WHITE);
                    }
                }
                self.text(x-366.*s,556.,1.85*s,"M   Sound       V   Boost shake       N   Next map after finish       Esc   Back",WHITE);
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
                Mode => ["Single player", "Split screen", "Controls", "Quit"][i],
                Map => TRACKS.get(i).map_or("Back", |t| t.name),
                Cars => [
                    if split && self.rig.player == 0 {
                        "Next player"
                    } else {
                        "Start race"
                    },
                    PAINTS[self.rig.paint[self.rig.player]],
                    "Inspect",
                    "Back",
                ][i],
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
            let col = if focus { 0x061125 } else { WHITE };
            self.text(x + 20., y + h / 2. - size * 4., size, label, col);
            if page == Cars && i == 1 {
                self.text(x + w - 56., y + 20., 1.9, "<  >", col);
            }
        }
    }
}
const PAINTS: [&str; 4] = ["Iris", "Crimson", "Glacier", "Amber"];

#[cfg(test)]
mod tests {
    use super::*;
    fn click(r: &mut Rig, level: &mut usize, split: &mut bool, x: i32, y: i32) -> Action {
        let e = Event::MouseButtonDown {
            timestamp: 0,
            window_id: 1,
            which: 0,
            mouse_btn: MouseButton::Left,
            clicks: 1,
            x,
            y,
        };
        r.navigate(&e, (1280, 720), level, split)
    }
    #[test]
    fn mouse_duel_selects_both_paints_and_operates_car() {
        let mut r = Rig::default();
        let mut level = 0;
        let mut split = false;
        click(&mut r, &mut level, &mut split, 170, 380);
        assert!(split);
        assert_eq!(r.page, Map);
        click(&mut r, &mut level, &mut split, 180, 301);
        assert_eq!(level, 2);
        assert_eq!(r.page, Cars);
        click(&mut r, &mut level, &mut split, 160, 392);
        assert_eq!(r.paint[0], 1);
        click(&mut r, &mut level, &mut split, 158, 450);
        assert_eq!(r.page, Inspect);
        click(&mut r, &mut level, &mut split, 250, 665);
        r.advance(1.);
        assert_eq!(r.doors, [1., 0.]);
        click(&mut r, &mut level, &mut split, 450, 665);
        click(&mut r, &mut level, &mut split, 640, 665);
        r.advance(1.);
        assert_eq!(r.doors, [1.; 2]);
        assert_eq!(r.lamps, 0.);
        click(&mut r, &mut level, &mut split, 800, 665);
        assert!(r.cockpit);
        click(&mut r, &mut level, &mut split, 800, 665);
        assert!(r.console && r.cockpit);
        click(&mut r, &mut level, &mut split, 800, 665);
        assert!(!r.console && !r.cockpit);
        click(&mut r, &mut level, &mut split, 980, 665);
        r.advance(1.);
        assert_eq!(r.page, Cars);
        assert!(!r.cockpit);
        assert_eq!(r.doors, [0.; 2]);
        click(&mut r, &mut level, &mut split, 180, 322);
        assert_eq!(r.player, 1);
        click(&mut r, &mut level, &mut split, 160, 392);
        assert_eq!(r.paint, [1, 2]);
        assert_eq!(
            click(&mut r, &mut level, &mut split, 180, 322),
            Action::Start
        );
    }
    #[test]
    fn mouse_controls_page_returns_to_mode_select() {
        let mut r = Rig::default();
        let (mut level, mut split) = (0, false);
        click(&mut r, &mut level, &mut split, 112, 455);
        assert_eq!(r.page, Controls);
        click(&mut r, &mut level, &mut split, 560, 635);
        assert_eq!(r.page, Mode);
        click(&mut r, &mut level, &mut split, 180, 316);
        assert!(!split);
        click(&mut r, &mut level, &mut split, 180, 190);
        assert_eq!(
            click(&mut r, &mut level, &mut split, 180, 320),
            Action::Start
        );
    }
}
