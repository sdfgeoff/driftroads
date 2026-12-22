//! One frame-local depth atlas shared by every view. Four 512px sun regions
//! above 32 256px spots (up to four headlamps, two tails and one glow per car).
use super::*;
const TILE: i32 = 256;
const SPOTS: usize = 32;
const SUN: usize = 4;
pub(super) struct Atlas {
    fbo: gl::Framebuffer,
    depth: gl::Texture,
    pub(super) sun_slots: [usize; SUN],
}
impl Atlas {
    pub unsafe fn new(g: &gl::Context) -> Self {
        let depth = g.create_texture().unwrap();
        g.active_texture(gl::TEXTURE9);
        g.bind_texture(gl::TEXTURE_2D, Some(depth));
        g.tex_image_2d(
            gl::TEXTURE_2D,
            0,
            gl::DEPTH_COMPONENT24 as i32,
            8 * TILE,
            6 * TILE,
            0,
            gl::DEPTH_COMPONENT,
            gl::UNSIGNED_INT,
            gl::PixelUnpackData::Slice(None),
        );
        for param in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER] {
            g.tex_parameter_i32(gl::TEXTURE_2D, param, gl::LINEAR as i32);
        }
        g.tex_parameter_i32(
            gl::TEXTURE_2D,
            gl::TEXTURE_COMPARE_MODE,
            gl::COMPARE_REF_TO_TEXTURE as i32,
        );
        g.active_texture(gl::TEXTURE0);
        let fbo = g.create_framebuffer().unwrap();
        g.bind_framebuffer(gl::FRAMEBUFFER, Some(fbo));
        g.framebuffer_texture_2d(
            gl::FRAMEBUFFER,
            gl::DEPTH_ATTACHMENT,
            gl::TEXTURE_2D,
            Some(depth),
            0,
        );
        g.draw_buffers(&[gl::NONE]);
        g.read_buffer(gl::NONE);
        assert_eq!(
            g.check_framebuffer_status(gl::FRAMEBUFFER),
            gl::FRAMEBUFFER_COMPLETE
        );
        g.bind_framebuffer(gl::FRAMEBUFFER, None);
        Self {
            depth,
            fbo,
            sun_slots: [0; SUN],
        }
    }
}
fn tile(i: usize) -> [i32; 4] {
    let n = i as i32;
    if i < SUN {
        [2 * n, 4, 2, 2]
    } else {
        let j = n - SUN as i32;
        [j % 8, j / 8, 1, 1]
    }
}
// Reuse a sun tile only when both target centres fit comfortably in its
// fully shadowed area. Never chain aliases across a line of drivers.
fn sun_slots(cars: &[Car]) -> [usize; SUN] {
    let mut slots = [0; SUN];
    for (id, c) in cars.iter().enumerate() {
        slots[id] = (0..id)
            .find(|&other| {
                slots[other] == other
                    && c.finish.is_none()
                    && cars[other].finish.is_none()
                    && sun_center(c).distance_squared(sun_center(&cars[other])) <= 144.
            })
            .unwrap_or(id);
    }
    slots
}
fn sun_center(c: &Car) -> Vec3 {
    c.p + c.road.up() * 0.83 + c.road.forward() * 18.
}
impl Render {
    pub(super) fn prepare_race(&mut self, t: &Track, cars: &[Car]) {
        unsafe {
            self.course
                .ensure(&self.gl, t, self.stream, self.stream_buffer);
        }
        self.shadow_triangles = 0;
        if !self.rig.reflections && !self.rig.shadows {
            return;
        }
        self.shadows.sun_slots = sun_slots(cars);
        let lights = self.lights(cars, 0, false);
        assert!(lights.len() <= SPOTS);
        let mut matrices = [[0.; 16]; SUN + SPOTS];
        let sun = Vec3::from_array(t.sky.sun).normalize();
        let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        if self.rig.shadows {
            unsafe {
                let g = &self.gl;
                g.bind_framebuffer(gl::FRAMEBUFFER, Some(self.shadows.fbo));
                g.depth_mask(true);
                g.clear(gl::DEPTH_BUFFER_BIT);
            }
        }
        for (id, c) in cars.iter().enumerate() {
            let origin = c.p + c.road.up() * 0.83;

            if self.rig.shadows {
                unsafe {
                    let g = &self.gl;
                    g.bind_framebuffer(gl::FRAMEBUFFER, Some(self.shadows.fbo));
                    g.enable(gl::DEPTH_TEST);
                    g.enable(gl::POLYGON_OFFSET_FILL);
                    g.polygon_offset(1.5, 2.);
                    if self.shadows.sun_slots[id] == id {
                        self.timings.begin(g, "Sun shadows");
                        let center = sun_center(c);
                        let sun_matrix = Mat4::orthographic_rh_gl(-44., 44., -44., 44., 0.1, 400.)
                            * Mat4::look_at_rh(center + sun * 200., center, up);
                        matrices[id] = sun_matrix.to_cols_array();
                        self.shadow_triangles += self.shadow_tile(id, sun_matrix, cars, None);
                    }
                    self.timings.begin(g, "Lamp shadows");
                    for (i, l) in lights
                        .iter()
                        .enumerate()
                        .filter(|(_, l)| l.owner == id && l.resolution > 0)
                    {
                        let m = Mat4::perspective_rh_gl(l.outer * 2., 1., 0.08, l.range)
                            * Mat4::look_to_rh(l.position, l.direction, l.up);
                        matrices[SUN + i] = m.to_cols_array();
                        self.shadow_triangles += self.shadow_tile(SUN + i, m, cars, Some(l));
                    }
                    g.disable(gl::POLYGON_OFFSET_FILL);
                    g.bind_framebuffer(gl::FRAMEBUFFER, None);
                }
            }
            if self.rig.reflections {
                self.timings.begin(&self.gl, "Reflections");
                for (n, other) in cars.iter().enumerate() {
                    if n != id && other.finish.is_none() {
                        self.ribbon(other, TINT[n], self.rig.model[n]);
                    }
                }
                unsafe {
                    self.capture(origin, cars, id);
                }
            }
            self.data.clear();
        }
        if self.rig.shadows {
            unsafe {
                let g = &self.gl;
                g.active_texture(gl::TEXTURE9);
                g.bind_texture(gl::TEXTURE_2D, Some(self.shadows.depth));
                g.active_texture(gl::TEXTURE0);
                for p in [&self.programs.world, &self.programs.vehicle] {
                    p.bind(g);
                    g.uniform_matrix_4_f32_slice(
                        p.loc("shadowMatrix[0]"),
                        false,
                        matrices.as_flattened(),
                    );
                }
            }
        }
    }
    unsafe fn shadow_tile(
        &self,
        index: usize,
        m: Mat4,
        cars: &[Car],
        spot: Option<&cluster::Light>,
    ) -> usize {
        let g = &self.gl;
        let [x, y, size, _] = tile(index).map(|v| v * TILE);
        let h = spot.map_or(size, |l| i32::from(l.resolution));
        let pass = lod::View::light(m, h, spot);
        g.viewport(x, y, h, h);
        self.programs.world_depth.matrix(g, m);
        let triangles = self.course.draw(g, self.stream, &pass, true);
        self.programs.car_depth.matrix(g, m);
        for (n, c) in cars.iter().enumerate() {
            if spot.is_some_and(|l| n == l.owner) {
                continue;
            }
            if let Some(density) = pass.car(c).filter(|_| c.finish.is_none() || n == index) {
                self.draw_vehicle(c, n, &self.programs.car_depth, false, density);
            }
        }
        triangles
    }
}
#[test]
fn atlas_tiles_cover_without_overlap() {
    let mut occupied = [[false; 8]; 6];
    for index in 0..SUN + SPOTS {
        let [x, y, w, h] = tile(index);
        for i in x..x + w {
            for j in y..y + h {
                assert!(!std::mem::replace(
                    &mut occupied[j as usize][i as usize],
                    true
                ));
            }
        }
    }
    assert!(occupied.iter().flatten().all(|&v| v));
}

#[test]
fn sun_regions_never_chain_across_distant_drivers() {
    let cars = [Car::new(0.), Car::new(10.), Car::new(20.), Car::new(30.)];
    assert_eq!(sun_slots(&cars), [0, 0, 2, 2]);
}
