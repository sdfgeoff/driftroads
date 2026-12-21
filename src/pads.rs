// Assign pads from the last seat backwards. One keyboard plus one pad works
// for a duel, and connecting another pad never steals an occupied slot.
use crate::{race::Input, Page, BINDINGS};
use sdl2::{
    controller::{Axis, Button as B, GameController},
    event::Event,
    keyboard::{Keycode as K, Mod},
    GameControllerSubsystem,
};

pub struct Pads {
    bus: Option<GameControllerSubsystem>,
    slots: [Option<GameController>; 4],
}

impl Pads {
    pub fn new(sdl: &sdl2::Sdl) -> Self {
        Self {
            bus: sdl.game_controller().ok(),
            slots: Default::default(),
        }
    }
    fn pad(&self, players: usize, id: usize) -> Option<&GameController> {
        self.slots[players - 1 - id].as_ref()
    }
    pub fn inputs(&self, players: usize, id: usize, k: &mut Input) {
        if let Some(p) = self.pad(players, id) {
            let stick = p.axis(Axis::LeftX) as f32 / 32768.;
            let digital = p.button(B::DPadRight) as i32 - p.button(B::DPadLeft) as i32;
            if digital != 0 {
                k.steer = digital as f32;
            } else if stick.abs() > 0.16 {
                k.steer = stick.signum() * ((stick.abs() - 0.16) / 0.84).powf(1.4);
            }
            k.jump |= p.button(B::A);
            k.overdrive |= p.button(B::X);
            k.brake |= p.axis(Axis::TriggerLeft) > 9000;
            k.gas |= p.axis(Axis::TriggerRight) > 9000;
        }
    }
    pub fn translate(
        &mut self,
        e: Event,
        players: usize,
        page: Option<Page>,
        finished: bool,
    ) -> Event {
        match e {
            Event::ControllerDeviceAdded { which, .. } => {
                if let (Some(bus), Some(slot)) =
                    (&self.bus, self.slots.iter_mut().find(|p| p.is_none()))
                {
                    *slot = bus.open(which).ok();
                }
            }
            Event::ControllerDeviceRemoved { which, .. } => {
                for slot in &mut self.slots {
                    if slot.as_ref().is_some_and(|pad| pad.instance_id() == which) {
                        *slot = None;
                    }
                }
            }
            Event::ControllerButtonDown { which, button, .. } => {
                if let Some(id) = (0..players).find(|&id| {
                    self.pad(players, id)
                        .is_some_and(|p| p.instance_id() == which)
                }) {
                    if let Some(event) = command(page, id, button, finished) {
                        return event;
                    }
                }
            }
            _ => {}
        }
        e
    }
}

fn command(page: Option<Page>, id: usize, button: B, finished: bool) -> Option<Event> {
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
            B::Y => K::C,
            B::A if finished => K::R,
            B::X if finished => K::N,
            _ => return None,
        },
    };
    let scancode = if page == Some(Page::Cars) {
        match button {
            B::DPadLeft => Some(BINDINGS[id][0]),
            B::DPadRight => Some(BINDINGS[id][1]),
            B::DPadUp => Some(BINDINGS[id][2]),
            B::DPadDown => Some(BINDINGS[id][3]),
            B::A => Some(BINDINGS[id][4]),
            _ => None,
        }
    } else {
        None
    };
    Some(Event::KeyDown {
        timestamp: 0,
        window_id: 0,
        keycode: Some(key),
        scancode,
        keymod: Mod::NOMOD,
        repeat: false,
    })
}
#[test]
fn each_pad_selects_its_own_car() {
    for (id, keys) in BINDINGS.iter().enumerate() {
        let Some(Event::KeyDown { scancode, .. }) =
            command(Some(Page::Cars), id, B::DPadRight, false)
        else {
            panic!()
        };
        assert_eq!(scancode, Some(keys[1]));
    }
    assert!(command(None, 0, B::A, false).is_none());
}
