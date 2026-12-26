mod cluster;
mod program;
use program::Batch;
mod course;
mod garage;
mod lod;
mod screen;
mod timing;
mod turntable;
pub use garage::{viewport, Action, Page};
pub fn action_row(finished: bool) -> f32 {
    if finished {
        110.
    } else {
        279.
    }
}
pub const TINT: [u32; 4] = [CY, PK, GOLD, 0x91ff67];
mod probe;
mod reference;
pub use reference::Reference;
mod shadows;
mod vehicle;
use crate::race::*;

use glam::{vec3, Mat4, Quat, Vec3};
use glow::{self as gl, HasContext};
pub const CY: u32 = 0x36faff;
pub const PK: u32 = 0xff327c;
pub const WHITE: u32 = 0xe0faff;
const GOLD: u32 = 0xffc145;
pub struct Render {
    pub gl: gl::Context,
    pub reference: Option<Reference>,
    pub timings: timing::Timings,
    pub shadow_triangles: usize,
    programs: program::Programs,
    clusters: cluster::Clusters,
    models: Vec<vehicle::Models>,
    course: course::Course,
    stream: gl::VertexArray,
    stream_buffer: gl::Buffer,
    pub rig: garage::Rig,
    atlas: gl::Texture,
    scene: gl::Texture,
    probes: [probe::Probe; 4],
    shadows: shadows::Atlas,

    glyphs: Vec<fontdue::Metrics>,
    data: Vec<f32>,
}
impl Render {
    pub unsafe fn new(g: gl::Context) -> Self {
        let programs = program::Programs::new(&g);
        let models = vehicle::ASSETS
            .iter()
            .map(|asset| vehicle::Models::load(&g, asset))
            .collect();
        let stream = g.create_vertex_array().unwrap();
        g.bind_vertex_array(Some(stream));
        let stream_buffer = g.create_buffer().unwrap();
        g.bind_buffer(gl::ARRAY_BUFFER, Some(stream_buffer));
        for i in 0..2 {
            g.enable_vertex_attrib_array(i);
            g.vertex_attrib_pointer_f32(i, 3, gl::FLOAT, false, 32, i as i32 * 12);
        }
        g.enable_vertex_attrib_array(2);
        g.vertex_attrib_pointer_f32(2, 2, gl::FLOAT, false, 32, 24);
        let texture = || {
            let t = g.create_texture().unwrap();
            g.bind_texture(gl::TEXTURE_2D, Some(t));
            for param in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
                g.tex_parameter_i32(gl::TEXTURE_2D, param, gl::CLAMP_TO_EDGE as i32);
            }
            g.tex_parameter_i32(
                gl::TEXTURE_2D,
                gl::TEXTURE_MIN_FILTER,
                gl::LINEAR_MIPMAP_LINEAR as i32,
            );
            t
        };
        let scene = texture();
        let atlas = texture();
        let font = fontdue::Font::from_bytes(
            include_bytes!("../assets/Chakra.ttf").as_slice(),
            Default::default(),
        )
        .unwrap();
        let mut pixels = vec![0u8; 1024 * 1024];
        let mut glyphs = vec![];
        for i in 0..96 {
            let (m, img) = font.rasterize((32 + i) as u8 as char, 68.);
            let offset = i % 10 * 100 + i / 10 * 92160;
            for y in 0..m.height {
                let j = offset + y * 1024;
                pixels[j..j + m.width].copy_from_slice(&img[y * m.width..(y + 1) * m.width]);
            }
            glyphs.push(m);
        }
        let segments = fontdue::Font::from_bytes(
            include_bytes!("../assets/Segment14.ttf").as_slice(),
            Default::default(),
        )
        .unwrap();
        for i in 0..10 {
            let (m, img) = segments.rasterize((b'0' + i as u8) as char, 76.);
            assert!(m.width < 96 && m.height < 98);
            for y in 0..m.height {
                let j = (924 + y) * 1024 + i * 100 + 4;
                pixels[j..j + m.width].copy_from_slice(&img[y * m.width..(y + 1) * m.width]);
            }
            glyphs.push(m);
        }
        g.tex_image_2d(
            gl::TEXTURE_2D,
            0,
            gl::R8 as i32,
            1024,
            1024,
            0,
            gl::RED,
            gl::UNSIGNED_BYTE,
            gl::PixelUnpackData::Slice(Some(&pixels)),
        );
        g.generate_mipmap(gl::TEXTURE_2D);
        Self {
            timings: timing::Timings::default(),
            shadow_triangles: 0,
            models,
            course: course::Course::new(&g, stream),
            stream,
            stream_buffer,
            rig: garage::Rig::default(),
            probes: std::array::from_fn(|_| probe::Probe::new(&g)),
            shadows: shadows::Atlas::new(&g),

            atlas,
            scene,
            glyphs,
            clusters: cluster::Clusters::new(&g),
            gl: g,
            reference: None,
            programs,
            data: vec![],
        }
    }
    fn draw(&mut self, m: Mat4, batch: Batch) {
        unsafe {
            let g = &self.gl;
            self.programs.batch(g, batch, m);
            if matches!(batch, Batch::Hud) {
                g.bind_texture(gl::TEXTURE_2D, Some(self.atlas));
            }
            g.buffer_data_u8_slice(
                gl::ARRAY_BUFFER,
                bytemuck::cast_slice(&self.data),
                gl::STREAM_DRAW,
            );
            g.draw_arrays(gl::TRIANGLES, 0, (self.data.len() / 8) as i32);
            self.data.clear();
        }
    }
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: u32) {
        let color = vec3(
            (col >> 16) as f32,
            ((col >> 8) & 255) as f32,
            (col & 255) as f32,
        ) / 255.;
        for p in [a, b, c, a, c, d] {
            self.data.extend(p.to_array());
            self.data.extend(color.to_array());
            self.data.extend([-1., 0.]);
        }
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        let a = vec3(x, y, 0.);
        let b = a + Vec3::X * w;
        self.quad(a, b, b + Vec3::Y * h, a + Vec3::Y * h, c)
    }
    pub fn uv_overlay(&mut self) {
        self.uv(-1., 0., 0., 0.);
    }
    fn uv(&mut self, u: f32, v: f32, w: f32, h: f32) {
        let base = self.data.len() - 48;
        for (i, (a, b)) in [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)]
            .into_iter()
            .enumerate()
        {
            self.data[base + 8 * i + 6] = u + w * a;
            self.data[base + 8 * i + 7] = v + h * b;
        }
    }
    pub fn text(&mut self, mut x: f32, y: f32, size: f32, s: &str, col: u32) {
        let scale = size * 10.5 / 68.;
        for ch in s.bytes() {
            let i = (ch.clamp(32, 126) - 32) as usize;
            let m = self.glyphs[i];
            let (w, h) = (m.width as f32, m.height as f32);
            self.rect(
                x + m.xmin as f32 * scale,
                y + size * 7.6 - (h + m.ymin as f32) * scale,
                w * scale,
                h * scale,
                col,
            );
            self.uv(
                (i % 10 * 100) as f32 / 1024.,
                (i / 10 * 90) as f32 / 1024.,
                w / 1024.,
                h / 1024.,
            );
            x += (m.advance_width + 2.) * scale;
        }
    }
    pub fn gauge(&mut self, width: f32, c: &Car) {
        let scale = (width / 800.).clamp(0.68, 1.);
        let x = width - 135. * scale;
        let y = 720. - 81. * scale;
        let speed = c.speed().round().min(999.) as u32;
        // The gauge uses a separate negative UV range in the HUD shader.
        self.rect(
            x - 125. * scale,
            y - 125. * scale,
            250. * scale,
            200. * scale,
            (speed.min(360) * 255 / 360) << 16,
        );
        self.uv(-5., -1., 2., 1.6);
        let full = self.glyphs[104];
        let unit = scale * 51. / full.height as f32;
        for (slot, digit) in [speed / 100, speed / 10 % 10, speed % 10]
            .into_iter()
            .enumerate()
        {
            let left = x + (slot as f32 - 1.) * 44. * scale - full.width as f32 * unit * 0.5;
            for (n, col) in [(8, 0x541019), (digit, 0xff2927)] {
                let m = self.glyphs[96 + n as usize];
                let w = m.width as f32;
                let h = m.height as f32;
                self.rect(
                    left + (m.xmin - full.xmin) as f32 * unit,
                    y + 21. * scale - (m.ymin - full.ymin) as f32 * unit - h * unit,
                    w * unit,
                    h * unit,
                    col,
                );
                self.uv(
                    (n * 100 + 4) as f32 / 1024.,
                    924. / 1024.,
                    w / 1024.,
                    h / 1024.,
                );
            }
        }
        self.text(
            x - 20. * scale,
            y - 53. * scale,
            1.55 * scale,
            "KM/H",
            WHITE,
        );
        for i in 0..4 {
            let active = c.charge.floor() > i as f32;
            self.rect(
                x + (i as f32 * 20. - 39.) * scale,
                y + 34. * scale,
                17. * scale,
                17. * scale,
                if active { 0xffed39 } else { 0x40351c },
            );
            if i == c.charge.floor() as i32 {
                self.rect(
                    x + (i as f32 * 20. - 39.) * scale,
                    y + 34. * scale,
                    17. * scale * c.charge.fract(),
                    17. * scale,
                    GOLD,
                );
            }
        }
    }
    pub fn hud(&mut self, w: f32) {
        self.draw(
            Mat4::orthographic_rh_gl(0., w, 720., 0., -1., 1.),
            Batch::Hud,
        )
    }
    pub fn view(&mut self, viewport: [i32; 4], t: &Track, cars: &[Car], id: usize, menu: bool) {
        let [x, y, w, h] = viewport;
        unsafe {
            self.gl.viewport(x, y, w, h);
        }
        let c = &cars[id];
        let rush = (c.speed() / 306.).clamp(0., 1.);
        let drop = (-c.height()).clamp(0., 5.);
        let local_up = c.road.up();
        let view_rotation =
            c.road.rot * Quat::from_rotation_y(if c.wait > 0. { 0. } else { c.camera_yaw });
        let forward = view_rotation * Vec3::Z;
        let right = view_rotation * Vec3::X;
        let ground = c.p - local_up * c.height().max(-5.);
        let mut eye = ground
            + right * c.impact * (c.distance * 4.).sin()
            + local_up * (4.7 - rush * 1.38 + c.height().max(0.) * 0.55 + drop * 0.15)
            - forward * (9.5 + rush);
        let mut target =
            ground + local_up * (1.35 + c.height().max(0.) * 0.35 - drop * 1.55) + forward * 13.;
        let kick = view_rotation * c.boost_kick();
        eye += kick;
        target -= kick * 1.25;
        let cabin = self.rig.cockpit[id] && c.wait <= 0. && !results_ready(cars);
        let mut up = local_up + right * c.bank * 0.075;
        let mut fov = 0.95 + rush * 0.30;
        if menu || cabin {
            (eye, target, up, fov) = self.rig.camera(c, id, w as f32 / h as f32);
            if cabin && !menu {
                let kick = view_rotation * c.boost_kick() * 0.12;
                eye += kick;
                target += kick * 0.6;
            }
        }
        if let Some(shot) = self.reference {
            (eye, target, up, fov) = shot.camera(c);
        }
        let follow = if cabin { 0. } else { drop / 5. };
        target = target.lerp(c.p + local_up * 0.8, follow);
        if !menu && !cabin && c.finish_age() > 0.35 {
            // Rotate around the slowing car, then frame the whole arrival area.
            // All views converge on the same shot before the results overlay.
            let u = ((c.finish_age() - 0.35) / (RESULTS_DELAY - 0.35)).min(1.);
            let blend = u * u * (3. - 2. * u);
            let angle = blend * 2.82;
            let radius = (cars.len() as f32 * 5.6 * h as f32 / w as f32).max(13.);
            let focus = ground.lerp(c.road.p, blend);
            let orbit = right * angle.sin() - forward * angle.cos();
            let offset = eye - ground;
            eye = focus
                + orbit * ((9.5 + rush) * (1. - blend) + radius * blend)
                + local_up * (offset.dot(local_up) * (1. - blend) + 4.8 * blend);
            let aim_height = (target - ground).dot(local_up);
            target = focus - orbit * (13. * (1. - blend))
                + local_up * (aim_height * (1. - blend) + 3.3 * blend);
            fov += (0.80 - fov) * blend;
        }
        let near = if cabin { 0.035 } else { 0.15 };
        let mut projection = Mat4::from_scale(vec3(-1., 1., 1.))
            * Mat4::perspective_rh_gl(fov, w as f32 / h as f32, near, cluster::FAR);
        if let Some(shot) = self.reference {
            shot.shift(&mut projection);
        }
        let view = Mat4::look_at_rh(eye, target, up);
        let matrix = projection * view;
        self.timings.begin(&self.gl, "View setup");
        let lights = self.lights(cars, id, menu);
        unsafe {
            let g = &self.gl;
            self.clusters.upload(g, projection, view, near, &lights);
            let programs = &self.programs;
            let background = if menu {
                &programs.studio
            } else {
                &programs.sky
            };
            background.camera(g, viewport, eye);
            g.uniform_matrix_4_f32_slice(
                background.loc("inverseCamera"),
                false,
                &matrix.inverse().to_cols_array(),
            );
            if menu {
                cluster::Clusters::configure(g, background, near);
                g.uniform_matrix_4_f32_slice(background.loc("view"), false, &view.to_cols_array());
                g.uniform_3_f32_slice(background.loc("centre"), &c.p.to_array());
            } else {
                background.sky(g, t.sky);
                programs.world.camera(g, viewport, eye);
                programs.world.sky(g, t.sky);
                cluster::Clusters::configure(g, &programs.world, near);
            }
            let vehicle = &programs.vehicle;
            vehicle.camera(g, viewport, eye);
            vehicle.sky(g, t.sky);
            cluster::Clusters::configure(g, vehicle, near);
            g.uniform_1_i32(vehicle.loc("dynamicProbe"), self.rig.reflections as i32);
            g.uniform_1_i32(vehicle.loc("studio"), menu as i32);
            g.uniform_1_i32(vehicle.loc("cabin"), cabin as i32);
            for shader in [&programs.world, vehicle, &programs.studio] {
                shader.bind(g);
                g.uniform_1_i32(shader.loc("hasShadows"), (!menu && self.rig.shadows) as i32);
                g.uniform_1_i32(shader.loc("sunIndex"), self.shadows.sun_slots[id] as i32);
            }
            programs.post.camera(g, viewport, eye);
            g.uniform_1_i32(programs.post.loc("studio"), menu as i32);
            g.uniform_1_f32(programs.post.loc("rush"), rush * rush);
        }
        if menu {
            self.studio(matrix, eye, c, id, viewport);
            return;
        }
        self.rect(-1., -1., 2., 2., 0);
        self.timings.begin(&self.gl, "Sky");
        self.draw(Mat4::IDENTITY, Batch::Sky);
        self.timings.begin(&self.gl, "Course");
        let pass = lod::View::new(matrix, h);
        // Avoid filling the chase camera with a trailing driver's bonnet.
        let visible = |n: usize, car: &Car| {
            let delta = car.p - c.p;
            let behind = -delta.dot(forward);
            let lateral = delta.dot(right).abs();
            n == id || cabin || c.finish_age() > 0.4 || !(behind > 2.5 && lateral < 2.4)
        };

        unsafe {
            self.programs.batch(&self.gl, Batch::World, matrix);
            self.course.draw(
                &self.gl,
                self.stream,
                &pass,
                false,
                c.air
                    .then(|| (eye.lerp(c.p, 0.5), eye.distance(c.p) * 0.5 + 3.)),
            );
        }
        self.timings.begin(&self.gl, "Cars");
        unsafe {
            self.programs.vehicle.matrix(&self.gl, matrix);
        }
        unsafe {
            let g = &self.gl;
            for glass in [false, true] {
                if glass {
                    g.enable(gl::BLEND);
                    g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                    g.depth_mask(false);
                }
                for (n, car) in cars.iter().enumerate() {
                    if let Some(density) = pass.car(car).filter(|_| visible(n, car)) {
                        g.active_texture(gl::TEXTURE1);
                        g.bind_texture(gl::TEXTURE_CUBE_MAP, Some(self.probes[n].texture));
                        self.draw_vehicle(car, n, &self.programs.vehicle, glass, density);
                    }
                }
            }
            g.depth_mask(true);
            g.disable(gl::BLEND);
        }
        self.timings.begin(&self.gl, "Trails");
        for (n, car) in cars.iter().enumerate() {
            if visible(n, car) {
                self.ribbon(car, TINT[n], self.rig.model[n]);
            }
        }
        self.draw(matrix, Batch::Trail);
        self.timings.begin(&self.gl, "Resolve and mips");
        unsafe {
            let g = &self.gl;
            g.bind_texture(gl::TEXTURE_2D, Some(self.scene));
            g.copy_tex_image_2d(gl::TEXTURE_2D, 0, gl::RGB, x, y, w, h, 0);
            g.generate_mipmap(gl::TEXTURE_2D);
        }
        self.rect(-1., -1., 2., 2., 0);
        self.timings.begin(&self.gl, "Post");
        self.draw(Mat4::IDENTITY, Batch::Post);
    }
    fn studio(&mut self, matrix: Mat4, eye: Vec3, c: &Car, id: usize, viewport: [i32; 4]) {
        let [x, y, w, h] = viewport;
        let reflect = vec3(1., -1., 1.);
        unsafe {
            let g = &self.gl;
            let vehicle = &self.programs.vehicle;
            let show = |transform: Mat4, viewer: Vec3| {
                g.enable(gl::DEPTH_TEST);
                g.disable(gl::BLEND);
                vehicle.matrix(g, transform);
                g.uniform_3_f32_slice(vehicle.loc("eye"), &viewer.to_array());
                self.draw_vehicle(c, id, &self.programs.vehicle, false, f32::INFINITY);
                g.enable(gl::BLEND);
                g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                g.depth_mask(false);
                self.draw_vehicle(c, id, &self.programs.vehicle, true, f32::INFINITY);
                g.depth_mask(true);
                g.disable(gl::BLEND);
            };
            g.enable(gl::SCISSOR_TEST);
            g.scissor(x, y, w, h);
            g.clear_color(0., 0., 0., 0.);
            g.clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
            show(matrix * Mat4::from_scale(reflect), eye * reflect);
            g.bind_texture(gl::TEXTURE_2D, Some(self.scene));
            g.copy_tex_image_2d(gl::TEXTURE_2D, 0, gl::RGB, x, y, w, h, 0);
            g.generate_mipmap(gl::TEXTURE_2D);
            g.clear(gl::DEPTH_BUFFER_BIT);
            g.disable(gl::SCISSOR_TEST);
        }
        self.rect(-1., -1., 2., 2., 0);
        self.draw(Mat4::IDENTITY, Batch::Studio);
        unsafe {
            let g = &self.gl;
            self.programs.vehicle.matrix(g, matrix);
            g.uniform_3_f32_slice(self.programs.vehicle.loc("eye"), &eye.to_array());
            g.enable(gl::DEPTH_TEST);
            self.draw_vehicle(c, id, &self.programs.vehicle, false, f32::INFINITY);
            g.enable(gl::BLEND);
            g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
            g.depth_mask(false);
            self.draw_vehicle(c, id, &self.programs.vehicle, true, f32::INFINITY);
            g.depth_mask(true);
            g.disable(gl::BLEND);
            g.bind_texture(gl::TEXTURE_2D, Some(self.scene));
            g.copy_tex_image_2d(gl::TEXTURE_2D, 0, gl::RGB, x, y, w, h, 0);
            g.generate_mipmap(gl::TEXTURE_2D);
        }
        self.rect(-1., -1., 2., 2., 0);
        self.draw(Mat4::IDENTITY, Batch::Post);
    }
    // Analytic fragments use the same impact time in every viewport and probe.
    fn explosion(&mut self, c: &Car, tint: u32) {
        let age = RECOVERY - c.wait;
        let up = c.road.up();
        let right = c.road.right();
        let origin = c.p + up * 0.83;
        for i in 0..116 {
            let seed = (i as u32).wrapping_mul(2654435769);
            let random = |shift: u32| ((seed >> shift) & 255) as f32 / 255.;
            let angle = i as f32 * 2.4;
            let ray = right * angle.cos() + c.road.forward() * angle.sin();
            let fire = i < 26;
            let life = if fire {
                0.25 + random(8) * 0.36
            } else {
                0.45 + random(8) * 0.95
            };
            let t = age / life;
            if t >= 1. {
                continue;
            }
            let velocity = ray * (4. + random(16) * 10.) + up * (1. + random(0) * 10.);
            let (p, x, y, color) = if fire {
                let p = origin + velocity * (0.17 * (1. - (-age * 6.).exp())) + up * age;
                let radius = (0.45 + random(16) * 1.3) * (1. - t * t);
                (
                    p,
                    right * radius,
                    up * radius,
                    if t < 0.23 { 0xffea88 } else { 0xff4608 },
                )
            } else {
                let p = origin + velocity * age - up * 10. * age * age;
                let axis = velocity - up * 20. * age;
                let width = axis.cross(c.road.forward()).normalize_or_zero() * 0.054 * (1. - t);
                (
                    p,
                    width,
                    axis * 0.027,
                    if i % 4 == 0 { tint } else { 0xff992e },
                )
            };
            self.quad(p - x - y, p + x - y, p + x + y, p - x + y, color);
            self.uv(-1., 2., 2., 2.);
        }
    }
    fn ribbon(&mut self, c: &Car, color: u32, model: usize) {
        if c.exploded {
            self.explosion(c, color);
        }
        if c.wait > 0. {
            return;
        }
        let fade = ((RESULTS_DELAY - c.finish_age()) / 0.85).clamp(0., 1.);
        for side in [-1., 1.] {
            for wing in [false, true] {
                let mut last: Option<([Vec3; 2], f32, Vec3)> = None;
                for (i, sample) in c.trail.iter().enumerate() {
                    let strength = if wing {
                        sample.wing(side)
                    } else {
                        sample.power
                    };
                    if wing && i > 44 {
                        break;
                    }
                    let lifetime = if wing { 44. } else { 76. + strength * 86. };
                    let age = (i as f32 + (c.finish_age() - COAST).max(0.) / DT) / lifetime;
                    let rot = sample.rotation;
                    let origin = if wing {
                        self.models[model]
                            .wing_tip(vehicle::ASSETS[model].tip * vec3(side, 1., 1.), sample.flap)
                    } else {
                        vehicle::ASSETS[model].engine * vec3(side, 1., 1.)
                    };
                    let flare = if wing {
                        side * age * strength * 1.3
                    } else {
                        0.
                    };
                    let center = sample.p + rot * (origin + Vec3::X * flare + Vec3::Y * 0.83);
                    let width = if wing {
                        0.08 + strength * 0.27
                    } else {
                        0.14 + strength * 0.34
                    };
                    let half = rot * Vec3::X * width * (1. + age * 0.25);
                    let linear = |tint: u32| {
                        vec3(
                            (tint >> 16) as f32,
                            ((tint >> 8) & 255) as f32,
                            (tint & 255) as f32,
                        ) / 255.
                    };
                    let tint = if wing {
                        WHITE
                    } else if sample.boost {
                        GOLD
                    } else {
                        color
                    };
                    let rgb = linear(tint) * strength * 0.83 * fade;
                    if let Some(([a, b], prev, old)) = last {
                        self.quad(a, b, center + half, center - half, 0);
                        self.uv(-1., prev, 2., age - prev);
                        let base = self.data.len() - 48;
                        for (j, col) in [old, old, rgb, old, rgb, rgb].into_iter().enumerate() {
                            let k = base + j * 8 + 3;
                            self.data[k..k + 3].copy_from_slice(&col.to_array());
                        }
                    }
                    last = Some(([center - half, center + half], age, rgb));
                }
            }
        }
    }
}
