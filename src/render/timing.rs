//! Optional native benchmark instrumentation. Use sequential, non-overlapping
//! GL_TIME_ELAPSED queries and read them only after the normal frame fence.
use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct Timings {
    pub enabled: bool,
    pool: Vec<(gl::Query, &'static str)>,
    used: usize,
    active: bool,
}

impl Timings {
    pub(super) fn begin(&mut self, g: &gl::Context, label: &'static str) {
        if !self.enabled {
            return;
        }
        self.end(g);
        unsafe {
            if self.used == self.pool.len() {
                self.pool
                    .push((g.create_query().expect("GPU timer"), label));
            }
            let slot = &mut self.pool[self.used];
            slot.1 = label;
            g.begin_query(gl::TIME_ELAPSED, slot.0);
        }
        self.active = true;
        self.used += 1;
    }
    pub(super) fn end(&mut self, g: &gl::Context) {
        if self.active {
            unsafe {
                g.end_query(gl::TIME_ELAPSED);
            }
            self.active = false;
        }
    }
    pub fn collect(&mut self, g: &gl::Context, totals: &mut BTreeMap<&'static str, u64>) {
        assert!(!self.active);
        for &(query, label) in &self.pool[..self.used] {
            let ns = unsafe { g.get_query_parameter_u32(query, gl::QUERY_RESULT) };
            assert_ne!(ns, u32::MAX, "GPU timer overflow");
            *totals.entry(label).or_default() += u64::from(ns);
        }
        self.used = 0;
    }
    pub fn release(&mut self, g: &gl::Context) {
        for (query, _) in self.pool.drain(..) {
            unsafe {
                g.delete_query(query);
            }
        }
        self.enabled = false;
    }
}
