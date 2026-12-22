// Automatic seats take the remaining slots in reverse player order.
use crate::{
    race::{Input, DT},
    Page,
};
use sdl2::{
    controller::{Axis, Button as B, GameController},
    event::Event,
    keyboard::{Keycode as K, Mod, Scancode as S},
    GameControllerSubsystem,
};

mod config;
use config::{button_index, held, LT, RT};
pub use config::{Config, ACTIONS};

pub const BINDINGS: [[S; 8]; 4] = [
    [S::A, S::D, S::W, S::S, S::Space, S::LShift, S::C, S::H],
    [
        S::Left,
        S::Right,
        S::Up,
        S::Down,
        S::RShift,
        S::RCtrl,
        S::PageUp,
        S::PageDown,
    ],
    [S::J, S::L, S::I, S::K, S::U, S::O, S::Y, S::T],
    [
        S::Kp4,
        S::Kp6,
        S::Kp8,
        S::Kp5,
        S::Kp0,
        S::KpEnter,
        S::Kp7,
        S::Kp9,
    ],
];

impl Config {
    pub fn keyboard(
        &self,
        id: usize,
        players: usize,
        steering: &mut f32,
        down: impl Fn(S) -> bool,
    ) -> Input {
        let pressed = |a| down(self.key(id, a)) || (players == 1 && down(self.key(1, a)));
        let direction = pressed(1) as i32 - pressed(0) as i32;
        let direction = direction as f32;
        *steering = if direction == 0. {
            0.
        } else if *steering * direction <= 0. {
            direction * 0.37
        } else {
            direction * (steering.abs() + DT * 2.8).min(1.)
        };
        Input {
            steer: *steering,
            gas: pressed(2),
            brake: pressed(3),
            jump: pressed(4),
            overdrive: pressed(5),
        }
    }

    pub fn toggle(&self, players: usize, s: S) -> Option<(usize, usize)> {
        for id in 0..players.max(2) {
            for a in 6..8 {
                if self.key(id, a) == s {
                    return Some((id % players, a));
                }
            }
        }
        None
    }
}

pub struct Pads {
    triggers: [[bool; 2]; 4],
    bus: Option<GameControllerSubsystem>,
    slots: [Option<GameController>; 4],
}

impl Pads {
    pub fn new(sdl: &sdl2::Sdl) -> Self {
        Self {
            bus: sdl.game_controller().ok(),
            triggers: Default::default(),
            slots: Default::default(),
        }
    }
    pub fn inputs(&self, cfg: &Config, players: usize, id: usize, k: &mut Input) {
        if let Some(p) = cfg
            .slot(players, id)
            .and_then(|slot| self.slots[slot].as_ref())
        {
            let pressed = |a| held(p, cfg.layout.buttons[id][a]);
            let stick = p.axis(Axis::LeftX) as f32 / 32768.;
            let digital = pressed(1) as i32 - pressed(0) as i32;
            if digital != 0 {
                k.steer = digital as f32;
            } else if stick.abs() > 0.16 {
                k.steer = stick.signum() * ((stick.abs() - 0.16) / 0.84).powf(1.4);
            }
            k.jump |= pressed(4);
            k.overdrive |= pressed(5);
            k.brake |= pressed(3);
            k.gas |= pressed(2);
        }
    }
    pub fn translate(
        &mut self,
        e: Event,
        players: usize,
        page: Option<Page>,
        finished: bool,
        cfg: &mut Config,
    ) -> Option<Event> {
        let mut press = None;
        match e {
            Event::ControllerDeviceAdded { which, .. } => {
                if let (Some(bus), Some(slot)) =
                    (&self.bus, self.slots.iter_mut().find(|p| p.is_none()))
                {
                    *slot = bus.open(which).ok();
                }
            }
            Event::ControllerDeviceRemoved { which, .. } => {
                if let Some(slot) = self.device(which) {
                    self.slots[slot] = None;
                    self.triggers[slot] = [false; 2];
                }
            }
            Event::ControllerButtonDown { which, button, .. } => {
                press = Some((self.device(which)?, Some(button), button_index(button)));
            }
            Event::ControllerAxisMotion {
                which,
                axis: axis @ (Axis::TriggerLeft | Axis::TriggerRight),
                value,
                ..
            } => {
                let slot = self.device(which)?;
                let side = usize::from(axis == Axis::TriggerLeft);
                let down = &mut self.triggers[slot][side];
                if !*down && value > 9000 {
                    *down = true;
                    press = Some((slot, None, Some(if side == 1 { LT } else { RT })));
                } else if value < 5000 {
                    *down = false
                }
            }
            Event::Quit { .. } => return Some(e),
            _ => {}
        }
        cfg.connected = self.slots.each_ref().map(Option::is_some);
        if page == Some(Page::Controls) && cfg.capture.is_some() {
            cfg.listen(&e, press.and_then(|p| p.2));
            return None;
        }
        if let Some((slot, b, code)) = press {
            let seat = (0..players).find(|&id| cfg.slot(players, id) == Some(slot));
            if page.is_some() && page != Some(Page::Cars) {
                return command(page, 0, b?, finished, cfg);
            }
            let id = seat?;
            if page.is_none() && !finished {
                if let Some(a) = (6..8).find(|&a| Some(cfg.layout.buttons[id][a]) == code) {
                    let s = cfg.key(id, a);
                    return Some(key_event(K::from_scancode(s).unwrap_or(K::C), Some(s)));
                }
            }
            return command(page, id, b?, finished, cfg);
        }
        Some(e)
    }
    fn device(&self, which: u32) -> Option<usize> {
        self.slots
            .iter()
            .position(|p| p.as_ref().is_some_and(|p| p.instance_id() == which))
    }
}

fn command(
    page: Option<Page>,
    id: usize,
    button: B,
    finished: bool,
    cfg: &Config,
) -> Option<Event> {
    let key = match page {
        Some(_) => match button {
            B::A => K::Return,
            B::B => K::Escape,
            B::DPadLeft => K::Left,
            B::DPadRight => K::Right,
            B::DPadUp => K::Up,
            B::DPadDown => K::Down,
            _ => return None,
        },
        None => match button {
            B::Start => K::P,
            B::Back => K::Escape,

            B::A if finished => K::R,
            B::X if finished => K::N,
            _ => return None,
        },
    };
    let scancode = if page == Some(Page::Cars) {
        match button {
            B::DPadLeft => Some(cfg.key(id, 0)),
            B::DPadRight => Some(cfg.key(id, 1)),
            B::DPadUp => Some(cfg.key(id, 2)),
            B::DPadDown => Some(cfg.key(id, 3)),
            B::A => Some(cfg.key(id, 4)),
            _ => None,
        }
    } else {
        None
    };
    Some(key_event(key, scancode))
}
fn key_event(key: K, scancode: Option<S>) -> Event {
    Event::KeyDown {
        timestamp: 0,
        window_id: 0,
        keycode: Some(key),
        scancode,
        keymod: Mod::NOMOD,
        repeat: false,
    }
}
#[test]
fn each_pad_selects_its_own_car() {
    for (id, keys) in BINDINGS.iter().enumerate() {
        let Some(Event::KeyDown { scancode, .. }) = command(
            Some(Page::Cars),
            id,
            B::DPadRight,
            false,
            &Config::default(),
        ) else {
            panic!()
        };
        assert_eq!(scancode, Some(keys[1]));
    }
    assert!(command(None, 0, B::A, false, &Config::default()).is_none());
}

#[test]
fn solo_accepts_arrows_without_sharing_them_in_a_duel() {
    let keys = |key| matches!(key, S::Up | S::Right | S::RCtrl);
    let mut steering = 0.;
    let solo = Config::default().keyboard(0, 1, &mut steering, keys);
    assert!(solo.gas && solo.overdrive && solo.steer > 0.);
    let first = Config::default().keyboard(0, 2, &mut steering, keys);
    assert!(!first.gas && !first.overdrive && first.steer == 0.);
    let second = Config::default().keyboard(1, 2, &mut steering, keys);
    assert!(second.gas && second.overdrive && second.steer > 0.);
}

#[test]
#[cfg(target_os = "linux")]
fn two_virtual_pads_drive_independent_seats() {
    use sdl2::sys::{
        SDL_JoystickAttachVirtual, SDL_JoystickClose, SDL_JoystickDetachVirtual,
        SDL_JoystickInstanceID, SDL_JoystickOpen, SDL_JoystickSetVirtualButton, SDL_JoystickType,
    };
    let sdl = sdl2::init().unwrap();
    let mut pads = Pads::new(&sdl);
    let mut events = sdl.event_pump().unwrap();
    let mut cfg = Config::default();
    // Ignore any physical controllers already connected to the test machine.
    events.poll_iter().for_each(drop);
    let mut devices = Vec::new();
    for _ in 0..2 {
        // SDL owns each virtual device until it is detached below.
        let index = unsafe {
            SDL_JoystickAttachVirtual(SDL_JoystickType::SDL_JOYSTICK_TYPE_GAMECONTROLLER, 6, 15, 0)
        };
        assert!(index >= 0);
        let joy = unsafe { SDL_JoystickOpen(index) };
        assert!(!joy.is_null());
        devices.push((index, joy));
    }
    let mut poll = |pads: &mut Pads, cfg: &mut Config| {
        events
            .poll_iter()
            .filter_map(|e| pads.translate(e, 2, None, false, cfg))
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|e| {
                if let Event::KeyDown {
                    scancode: Some(s), ..
                } = e
                {
                    cfg.toggle(2, s)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    };
    poll(&mut pads, &mut cfg);
    let slot: Vec<_> = devices
        .iter()
        .map(|&(_, joy)| {
            pads.device(unsafe { SDL_JoystickInstanceID(joy) } as u32)
                .unwrap()
        })
        .collect();
    cfg.layout.slots[0] = slot[0] + 1;
    cfg.layout.slots[1] = slot[1] + 1;
    for (id, b) in [B::Y, B::RightShoulder].into_iter().enumerate() {
        assert_eq!(
            unsafe { SDL_JoystickSetVirtualButton(devices[id].1, b as i32, 1) },
            0
        );
    }
    assert_eq!(
        unsafe { SDL_JoystickSetVirtualButton(devices[1].1, B::A as i32, 1) },
        0
    );
    let mut actions = poll(&mut pads, &mut cfg);
    actions.sort();
    assert_eq!(actions, [(0, 6), (1, 7)]);
    for id in 0..2 {
        let mut input = Input::default();
        pads.inputs(&cfg, 2, id, &mut input);
        assert_eq!(input.jump, id == 1);
    }
    for (index, joy) in devices.into_iter().rev() {
        unsafe {
            SDL_JoystickClose(joy);
            SDL_JoystickDetachVirtual(index);
        }
    }
}
