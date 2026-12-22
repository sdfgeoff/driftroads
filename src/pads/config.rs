//! Seat preferences and button capture shared by the picker and the race.
use super::*;
use serde::{Deserialize, Serialize};

pub const ACTIONS: [&str; 8] = [
    "Steer left",
    "Steer right",
    "Throttle",
    "Brake",
    "Jump / Ready",
    "Overdrive",
    "Camera",
    "Headlights",
];
const BUTTONS: [(B, &str); 13] = [
    (B::DPadLeft, "D-pad left"),
    (B::DPadRight, "D-pad right"),
    (B::A, "A"),
    (B::X, "X"),
    (B::Y, "Y"),
    (B::RightShoulder, "RB"),
    (B::LeftShoulder, "LB"),
    (B::B, "B"),
    (B::DPadUp, "D-pad up"),
    (B::DPadDown, "D-pad down"),
    (B::LeftStick, "Left stick click"),
    (B::RightStick, "Right stick click"),
    (B::Misc1, "Misc"),
];
pub(super) const RT: usize = BUTTONS.len();
pub(super) const LT: usize = RT + 1;
pub(super) fn button_index(b: B) -> Option<usize> {
    BUTTONS.iter().position(|&(button, _)| button == b)
}
pub(super) fn held(p: &GameController, code: usize) -> bool {
    match code {
        RT => p.axis(Axis::TriggerRight) > 9000,
        LT => p.axis(Axis::TriggerLeft) > 9000,
        _ => p.button(BUTTONS[code].0),
    }
}
fn button_name(code: usize) -> &'static str {
    match code {
        RT => "RT",
        LT => "LT",
        _ => BUTTONS[code].1,
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Layout {
    keys: [[i32; 8]; 4],
    pub(super) buttons: [[usize; 8]; 4],
    // 0 is automatic, 1..4 explicit, 5 keyboard only.
    pub(super) slots: [usize; 4],
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            keys: BINDINGS.map(|row| row.map(|k| k as i32)),
            buttons: [[0, 1, RT, LT, 2, 3, 4, 5]; 4],
            slots: [0; 4],
        }
    }
}
fn reserved(s: S) -> bool {
    matches!(s, S::Escape | S::Backspace | S::P | S::M | S::Return)
}
impl Layout {
    fn parse(data: &str) -> Option<Self> {
        let v: Self = serde_json::from_str(data).ok()?;
        let mut used = Vec::new();
        for &k in v.keys.iter().flatten() {
            if reserved(S::from_i32(k)?) || used.contains(&k) {
                return None;
            }
            used.push(k);
        }
        for row in v.buttons {
            if row
                .iter()
                .enumerate()
                .any(|(i, b)| *b > LT || row[..i].contains(b))
            {
                return None;
            }
        }
        for (i, &slot) in v.slots.iter().enumerate() {
            if slot > 5 || ((1..=4).contains(&slot) && v.slots[..i].contains(&slot)) {
                return None;
            }
        }
        Some(v)
    }
}
#[derive(Default)]
pub struct Config {
    pub(super) layout: Layout,
    pub seat: usize,
    pub capture: Option<usize>,
    pub status: String,
    pub connected: [bool; 4],
    dirty: bool,
}
impl Config {
    pub fn load(&mut self) {
        if let Some(layout) = storage::read().and_then(|s| Layout::parse(&s)) {
            self.layout = layout
        }
    }
    pub fn save(&mut self) {
        if self.dirty {
            self.dirty = false;
            if !storage::write(&serde_json::to_string(&self.layout).unwrap()) {
                self.status = "Storage unavailable. Changes apply this session.".into();
            }
        }
    }
    pub fn key(&self, id: usize, a: usize) -> S {
        S::from_i32(self.layout.keys[id][a]).unwrap()
    }
    pub fn bindings(&self, id: usize) -> [S; 8] {
        std::array::from_fn(|a| self.key(id, a))
    }
    pub fn slot(&self, players: usize, id: usize) -> Option<usize> {
        let slots = &self.layout.slots[..players];
        match slots[id] {
            0 => (1..=4)
                .filter(|s| !slots.contains(s))
                .nth(slots[id + 1..].iter().filter(|&&v| v == 0).count())
                .map(|s| s - 1),
            5 => None,
            n => Some(n - 1),
        }
    }
    pub fn label(&self, n: usize) -> String {
        let id = self.seat;
        match n {
            0 => format!("Player {}   >", id + 1),
            1 => match self.layout.slots[id] {
                0 => "Auto   >".into(),
                5 => "Keyboard only   >".into(),
                slot => format!(
                    "Pad {}{}   >",
                    slot,
                    if self.connected[slot - 1] {
                        ""
                    } else {
                        " (offline)"
                    }
                ),
            },
            18 => "Reset all".into(),
            19 => "Back".into(),
            _ if self.capture == Some(n) => "Press input...".into(),
            _ if n.is_multiple_of(2) => self.key(id, n / 2 - 1).name().into(),
            _ => button_name(self.layout.buttons[id][n / 2 - 1]).into(),
        }
    }
    pub fn edit(&mut self, n: usize) {
        self.status.clear();
        match n {
            0 => {
                self.seat = (self.seat + 1) % 4;
                return;
            }
            1 => {
                let mut slot = (self.layout.slots[self.seat] + 1) % 6;
                // Cycling through intermediate choices must leave other assignments intact.
                while (1..=4).contains(&slot) && self.layout.slots.contains(&slot) {
                    slot += 1;
                }
                self.layout.slots[self.seat] = slot;
            }
            18 => self.layout = Layout::default(),
            2..=17 => {
                self.capture = Some(n);
                return;
            }
            _ => return,
        }
        self.dirty = true;
    }
    pub fn listen(&mut self, e: &Event, pad: Option<usize>) {
        let Some(n) = self.capture else { return };
        let id = self.seat;
        let a = n / 2 - 1;
        match *e {
            Event::KeyDown {
                scancode: Some(S::Escape),
                ..
            }
            | Event::MouseButtonDown { .. }
            | Event::ControllerButtonDown {
                button: B::Back, ..
            } => {
                self.capture = None;
                self.status.clear();
                return;
            }
            Event::KeyDown {
                scancode: Some(s),
                repeat: false,
                ..
            } if n.is_multiple_of(2) => {
                if reserved(s) {
                    self.status = "Reserved key. Choose another.".into();
                    return;
                }
                let old = self.layout.keys[id][a];
                for key in self.layout.keys.iter_mut().flatten() {
                    if *key == s as i32 {
                        *key = old;
                        self.status = "Swapped key assignments".into();
                    }
                }
                self.layout.keys[id][a] = s as i32;
            }
            _ if n % 2 == 1 => {
                let Some(code) = pad else { return };
                let row = &mut self.layout.buttons[id];
                if let Some(other) = row.iter().position(|&v| v == code) {
                    row.swap(a, other);
                    self.status = "Swapped button assignments".into();
                }
                row[a] = code;
            }
            _ => return,
        }
        self.capture = None;
        self.dirty = true;
    }
}
#[cfg(not(target_os = "emscripten"))]
mod storage {
    fn path() -> Option<std::path::PathBuf> {
        Some(
            std::path::PathBuf::from(sdl2::filesystem::pref_path("sdfgeoff", "driftroads").ok()?)
                .join("controls.json"),
        )
    }
    pub fn read() -> Option<String> {
        std::fs::read_to_string(path()?).ok()
    }
    pub fn write(data: &str) -> bool {
        path().is_some_and(|p| std::fs::write(p, data).is_ok())
    }
}
#[cfg(target_os = "emscripten")]
mod storage {
    use std::ffi::{c_char, CStr, CString};
    extern "C" {
        fn emscripten_run_script_string(s: *const c_char) -> *const c_char;
    }
    fn run(script: &str) -> Option<String> {
        let js = CString::new(script).ok()?;
        let ptr = unsafe { emscripten_run_script_string(js.as_ptr()) };
        if ptr.is_null() {
            return None;
        }
        Some(unsafe { CStr::from_ptr(ptr) }.to_str().ok()?.into())
    }
    pub fn read() -> Option<String> {
        run("try { localStorage.getItem('driftroads.controls') || '' } catch { '' }")
    }
    pub fn write(data: &str) -> bool {
        let value = serde_json::to_string(data).unwrap();
        run(&format!(
            "try {{ localStorage.setItem('driftroads.controls',{value}); 'ok' }} catch {{ '' }}"
        ))
        .as_deref()
            == Some("ok")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assignments_reserve_only_active_players_pads() {
        let mut c = Config::default();
        let slots = |c: &Config, n| (0..n).map(|i| c.slot(n, i)).collect::<Vec<_>>();
        assert_eq!(slots(&c, 2), [Some(1), Some(0)]);
        c.edit(1);
        assert_eq!(slots(&c, 2), [Some(0), Some(1)]);
        c.seat = 2;
        c.edit(1);
        assert_eq!(slots(&c, 2), [Some(0), Some(1)]);
        assert_eq!(slots(&c, 4), [Some(0), Some(3), Some(1), Some(2)]);
        for _ in 0..3 {
            c.edit(1)
        }
        assert_eq!(slots(&c, 4), [Some(0), Some(2), None, Some(1)]);
    }
    #[test]
    fn rebind_swaps_conflicts_and_round_trips() {
        let mut c = Config::default();
        c.edit(14);
        c.listen(&key_event(K::U, Some(S::U)), None);
        assert_eq!(c.toggle(4, S::U), Some((0, 6)));
        assert!(c.keyboard(2, 4, &mut 0., |s| s == S::C).jump);
        c.edit(15);
        c.listen(
            &Event::ControllerButtonDown {
                which: 0,
                timestamp: 0,
                button: B::A,
            },
            Some(button_index(B::A).unwrap()),
        );
        assert_eq!(c.label(15), "A");
        assert_eq!(c.label(11), "Y");
        let data = serde_json::to_string(&c.layout).unwrap();
        let layout = Layout::parse(&data).unwrap();
        assert_eq!(layout.buttons, c.layout.buttons);
        assert_eq!(layout.keys, c.layout.keys);
        assert!(Layout::parse("bad").is_none());
        c.edit(18);
        assert_eq!(c.toggle(4, S::C), Some((0, 6)));
    }
}
