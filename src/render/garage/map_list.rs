//! Rows use logical HUD pixels. Back stays below the scrolling region.
use super::{Event, MouseButton, Rig, K, TRACKS};

pub(super) const VISIBLE: usize = 8;
pub(super) const TOP: f32 = 148.;
pub(super) const STEP: f32 = 55.;
pub(super) const HEIGHT: f32 = STEP * VISIBLE as f32 - 7.;

#[derive(Default)]
pub(super) struct MapList {
    pub first: usize,
    grab: Option<f32>,
    wheel: f32,
}

impl MapList {
    pub fn reveal(&mut self, index: usize, count: usize) {
        if index < count {
            self.first = self
                .first
                .clamp((index + 1).saturating_sub(VISIBLE), index)
                .min(count.saturating_sub(VISIBLE));
        }
    }
    pub fn thumb(&self, count: usize) -> Option<(f32, f32)> {
        if count <= VISIBLE {
            return None;
        }
        let height = (HEIGHT * VISIBLE as f32 / count as f32).max(32.);
        let y = TOP + (HEIGHT - height) * self.first as f32 / (count - VISIBLE) as f32;
        Some((y, height))
    }
    // Keep the preview on the same visible row while the list slides under it.
    fn scroll_to(&mut self, first: usize, selected: &mut usize, count: usize) {
        let row = selected.saturating_sub(self.first).min(VISIBLE - 1);
        self.first = first.min(count.saturating_sub(VISIBLE));
        *selected = (self.first + row).min(count - 1);
    }
    pub fn wheel(&mut self, delta: f32, selected: &mut usize, count: usize) {
        self.wheel += delta;
        let rows = self.wheel.trunc() as isize;
        self.wheel -= rows as f32;
        if rows != 0 {
            self.scroll_to(self.first.saturating_add_signed(rows), selected, count);
        }
    }
    pub fn press(&mut self, y: f32, selected: &mut usize, count: usize) {
        if let Some((top, h)) = self.thumb(count) {
            if y < top {
                self.scroll_to(self.first.saturating_sub(VISIBLE), selected, count);
            } else if y > top + h {
                self.scroll_to(self.first + VISIBLE, selected, count);
            } else {
                self.grab = Some(y - top);
            }
        }
    }
    pub fn drag(&mut self, y: f32, selected: &mut usize, count: usize) -> bool {
        let (Some(grab), Some((_, h))) = (self.grab, self.thumb(count)) else {
            return false;
        };
        let fraction = ((y - grab - TOP) / (HEIGHT - h)).clamp(0., 1.);
        self.scroll_to(
            (fraction * (count - VISIBLE) as f32).round() as usize,
            selected,
            count,
        );
        true
    }
    pub fn release(&mut self) {
        self.grab = None;
    }
}

impl Rig {
    pub(super) fn scroll_map(&mut self, e: &Event, size: (u32, u32)) -> bool {
        let scale = 720. / size.1 as f32;
        let count = TRACKS.len();
        match *e {
            Event::MouseWheel {
                y,
                precise_y,
                direction,
                ..
            } => {
                let amount = if precise_y != 0. { precise_y } else { y as f32 };
                let flipped = direction == sdl2::mouse::MouseWheelDirection::Flipped;
                self.maps.wheel(
                    if flipped { amount } else { -amount },
                    &mut self.selected,
                    count,
                );
                return true;
            }
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Left,
                x,
                y,
                ..
            } if count > VISIBLE => {
                let [left, _, w, _] = self.bounds(size.0 as f32 * scale, self.maps.first);
                let (u, v) = (x as f32 * scale, y as f32 * scale);
                if (left + w + 4. ..left + w + 34.).contains(&u)
                    && (TOP..=TOP + HEIGHT).contains(&v)
                {
                    self.maps.press(v, &mut self.selected, count);
                    return true;
                }
            }
            Event::MouseMotion { y, .. }
                if self.maps.drag(y as f32 * scale, &mut self.selected, count) =>
            {
                return true
            }
            Event::MouseButtonUp { .. }
            | Event::Window {
                win_event: sdl2::event::WindowEvent::FocusLost,
                ..
            } => self.maps.release(),
            Event::KeyDown {
                keycode: Some(key), ..
            } => {
                let last = count - 1;
                self.selected = match key {
                    K::Home => 0,
                    K::End => last,
                    K::PageUp => self.selected.min(last).saturating_sub(VISIBLE),
                    K::PageDown => (self.selected + VISIBLE).min(last),
                    K::Up | K::Left => (self.selected + count) % (count + 1),
                    K::Down | K::Right | K::Tab => (self.selected + 1) % (count + 1),
                    _ => return false,
                };
                self.maps.reveal(self.selected, count);
                return true;
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_list_scrolls_to_both_ends_and_respects_grab_position() {
        let mut list = MapList::default();
        let mut selected = 2;
        list.press(TOP + 15., &mut selected, 1000);
        assert!(list.drag(TOP + 15., &mut selected, 1000));
        assert_eq!(list.first, 0);
        list.drag(TOP + HEIGHT + 100., &mut selected, 1000);
        assert_eq!((list.first, selected), (992, 994));
        list.release();
        assert!(!list.drag(TOP, &mut selected, 1000));
        list.press(TOP, &mut selected, 1000);
        assert_eq!(list.first, 984);
        list.wheel(-2000., &mut selected, 1000);
        assert_eq!((list.first, selected), (0, 2));
        list.wheel(0.5, &mut selected, 1000);
        list.wheel(0.5, &mut selected, 1000);
        assert_eq!((list.first, selected), (1, 3));
        assert!(list.thumb(8).is_none());
    }
}
