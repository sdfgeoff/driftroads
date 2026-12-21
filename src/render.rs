mod garage;
pub use garage::{viewport, Action, Page};
pub const TINT: [u32; 4] = [CY, PK, GOLD, 0x91ff67];
mod probe;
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
    program: gl::Program,
    models: Vec<vehicle::Model>,
    stream: gl::VertexArray,
    pub rig: garage::Rig,
    atlas: gl::Texture,
    scene: gl::Texture,
    probe: probe::Probe,

    glyphs: Vec<fontdue::Metrics>,
    data: Vec<f32>,
}
impl Render {
    pub unsafe fn new(g: gl::Context) -> Self {
        let program = g.create_program().unwrap();
        for (kind, src) in [
            (
                gl::VERTEX_SHADER,
                r#"#version 330 core
 layout(location=0) in vec3 pos;
 layout(location=1) in vec3 color;
 uniform mat4 matrix;
 layout(location=2) in vec2 attrib;
 out vec2 uv;
 out vec3 world;
 out vec3 rgb;
 layout(location=3) in vec3 normal;
 layout(location=4) in vec2 st;
 layout(location=5) in vec3 emission;
 layout(location=6) in vec3 controls;
 layout(location=7) in vec4 tangent;
 out vec3 normalWS;
 out vec4 tangentWS;
 out vec2 tc;
 out vec3 glow;
 flat out vec2 material;
 uniform mat4 pose[9];
 uniform int mode;
 void main(){
   rgb=color;uv=attrib;world=pos;
   if(mode==7 || mode==8){
     mat4 model=pose[int(controls.x)];
     world=(model*vec4(pos,1.)).xyz;
     normalWS=mat3(model)*normal;
     tangentWS=vec4(mat3(model)*tangent.xyz,tangent.w);
     glow=emission;
     tc=st;
     material=controls.yz;
   }
   gl_Position=matrix*vec4(world,1.);
 }
 "#,
            ),
            (gl::FRAGMENT_SHADER, include_str!("scene.frag")),
        ] {
            let s = g.create_shader(kind).unwrap();
            g.shader_source(s, src);
            g.compile_shader(s);
            assert!(
                g.get_shader_compile_status(s),
                "{}",
                g.get_shader_info_log(s)
            );
            g.attach_shader(program, s);
            g.delete_shader(s);
        }
        g.link_program(program);
        assert!(
            g.get_program_link_status(program),
            "{}",
            g.get_program_info_log(program)
        );
        g.use_program(Some(program));
        let files: [&[u8]; 5] = [
            include_bytes!("../assets/fastback.glb"),
            include_bytes!("../assets/placeholders/08-longbow.glb"),
            include_bytes!("../assets/placeholders/10-crossfire.glb"),
            include_bytes!("../assets/placeholders/11-revenant.glb"),
            include_bytes!("../assets/placeholders/12-sundowner.glb"),
        ];
        let models = files
            .iter()
            .map(|file| vehicle::Model::load(&g, program, file))
            .collect();
        let stream = g.create_vertex_array().unwrap();
        g.bind_vertex_array(Some(stream));
        g.bind_buffer(gl::ARRAY_BUFFER, Some(g.create_buffer().unwrap()));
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
            models,
            stream,
            rig: garage::Rig::default(),
            probe: probe::Probe::new(&g, program),

            atlas,
            scene,
            glyphs,
            gl: g,
            program,
            data: vec![],
        }
    }
    fn draw(&mut self, m: Mat4, mode: i32) {
        unsafe {
            let g = &self.gl;
            if mode == 2 || mode == 4 {
                g.enable(gl::BLEND);
                g.blend_func(
                    gl::SRC_ALPHA,
                    if mode == 4 {
                        gl::ONE
                    } else {
                        gl::ONE_MINUS_SRC_ALPHA
                    },
                );
            } else {
                g.disable(gl::BLEND);
            }
            g.depth_mask(mode != 4);
            if mode == 2 {
                g.bind_texture(gl::TEXTURE_2D, Some(self.atlas));
            }
            if matches!(mode, 1 | 3 | 4) {
                g.enable(gl::DEPTH_TEST)
            } else {
                g.disable(gl::DEPTH_TEST)
            }
            g.uniform_1_i32(g.get_uniform_location(self.program, "mode").as_ref(), mode);
            g.uniform_matrix_4_f32_slice(
                g.get_uniform_location(self.program, "matrix").as_ref(),
                false,
                &m.to_cols_array(),
            );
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
        self.draw(Mat4::orthographic_rh_gl(0., w, 720., 0., -1., 1.), 2)
    }
    pub fn view(&mut self, viewport: [i32; 4], t: &Track, cars: &[Car], id: usize, menu: bool) {
        let [x, y, w, h] = viewport;
        unsafe {
            self.gl.viewport(x, y, w, h);
            self.gl.uniform_1_f32(
                self.gl.get_uniform_location(self.program, "tilt").as_ref(),
                (-cars[id].p.y * 0.085).max(0.),
            );
            self.gl.uniform_4_f32(
                self.gl
                    .get_uniform_location(self.program, "screen")
                    .as_ref(),
                x as f32,
                y as f32,
                w as f32,
                h as f32,
            );
        }
        self.rect(-1., -1., 2., 2., 0);
        self.draw(Mat4::IDENTITY, 0);
        let c = &cars[id];
        let z = c.p.z;
        let rush = (c.speed() / 306.).clamp(0., 1.);
        let drop = (-c.p.y).clamp(0., 22.);
        let heading = if c.wait > 0. {
            t.heading(c.progress())
        } else {
            c.camera_yaw
        };
        let forward = vec3(heading.sin(), 0., heading.cos());
        let mut eye = vec3(
            c.p.x + c.impact * (z * 4.).sin(),
            4.7 - rush * 1.38 + c.p.y.max(0.) * 0.55 + drop * 0.15,
            z,
        ) - forward * (9.5 + rush);
        let mut target = vec3(c.p.x, 1.35 + c.p.y.max(0.) * 0.35 - drop * 1.55, z) + forward * 13.;
        let kick = c.boost_kick();
        eye += kick;
        target -= kick * 1.25;
        let cabin = self.rig.cockpit && self.rig.model[id] == 0 && c.wait <= 0.;
        let mut up = Vec3::Y + vec3(forward.z, 0., -forward.x) * c.bank * 0.075;
        let mut fov = 0.95 + rush * 0.30;
        if menu || cabin {
            (eye, target, up, fov) = self.rig.camera(c, w as f32 / h as f32);
            if cabin && !menu {
                let kick = c.boost_kick() * 0.12;
                eye += kick;
                target += kick * 0.6;
            }
        }
        unsafe {
            let g = &self.gl;
            g.uniform_3_f32_slice(
                g.get_uniform_location(self.program, "eye").as_ref(),
                &eye.to_array(),
            );
            let poses: [[f32; 4]; 4] = std::array::from_fn(|n| match cars.get(n) {
                Some(car) if (!menu && car.finish.is_none()) || n == id => {
                    car.p.extend(car.yaw).to_array()
                }
                _ => [0., -999., 0., 0.],
            });
            g.uniform_4_f32_slice(
                g.get_uniform_location(self.program, "racers[0]").as_ref(),
                poses.as_flattened(),
            );
            g.uniform_1_f32(
                g.get_uniform_location(self.program, "lamps").as_ref(),
                self.rig.lamps,
            );
            g.uniform_1_i32(
                g.get_uniform_location(self.program, "cabin").as_ref(),
                cabin as i32,
            );
            g.uniform_1_f32(
                g.get_uniform_location(self.program, "rush").as_ref(),
                rush * rush,
            );
        }
        let follow = (drop / 5.).min(1.);
        target = target.lerp(c.p + Vec3::Y * 0.8, follow);
        let matrix = Mat4::perspective_rh_gl(
            fov,
            w as f32 / h as f32,
            if cabin { 0.035 } else { 0.15 },
            400.,
        ) * Mat4::look_at_rh(eye, target, up);
        // Looking down positive Z reverses the horizontal axis.
        let matrix = Mat4::from_scale(vec3(-1., 1., 1.)) * matrix;
        unsafe {
            self.gl.uniform_1_i32(
                self.gl
                    .get_uniform_location(self.program, "studio")
                    .as_ref(),
                menu as i32,
            );
        }
        if menu {
            self.studio(matrix, eye, c, id, viewport);
            return;
        }
        if c.wait > 0. {
            for row in -12..13 {
                for col in -12..13 {
                    let h = ((row * 413_i32 + col * 251).unsigned_abs() % 31) as f32;
                    let p = vec3(
                        (c.p.x / 10.).floor() * 10. + col as f32 * 10.,
                        -90. + h,
                        (z / 10.).floor() * 10. + row as f32 * 10.,
                    );
                    let a = Vec3::X * 8.;
                    let b = Vec3::Z * 8.;
                    self.quad(p, p + a, p + a + b, p + b, 0x191638);
                    let down = Vec3::NEG_Y * 40.;
                    for (from, to) in [
                        (p, p + a),
                        (p + a, p + a + b),
                        (p + b, p + a + b),
                        (p, p + b),
                    ] {
                        self.quad(from, to, to + down, from + down, 0x0a0922);
                    }
                    self.quad(
                        p,
                        p + a,
                        p + a + Vec3::Z * 0.4,
                        p + Vec3::Z * 0.4,
                        if h > 14. { CY } else { PK },
                    );
                }
            }
        }
        for i in ((z as i32 - 105) / 10)..((z as i32 + 275) / 10) {
            for side in [-1., 1.] {
                for j in 0..3 {
                    let seed = (i * 431 + j * 79 + side as i32 * 133)
                        .unsigned_abs()
                        .wrapping_mul(2654435761);
                    let x = side * (65. + j as f32 * 46. + (seed % 26) as f32);
                    let depth = i as f32 * 10.;
                    let h = ((seed >> 9) % 67) as f32 - 29.;
                    let a = vec3(x, -80., depth);
                    let b = a + Vec3::X * 8.;
                    let d = vec3(x, h, depth);
                    let e = d + Vec3::X * 8.;
                    self.quad(a, b, e, d, 0x090b23);
                    self.quad(b, e, e + Vec3::Z * 8., b + Vec3::Z * 8., 0x140f31);
                    let light = if seed.is_multiple_of(3) {
                        0xde296e
                    } else {
                        0x128daa
                    };
                    self.quad(d, e, e + Vec3::Y * 0.22, d + Vec3::Y * 0.22, light);
                    for k in 0..20 {
                        if seed & (1 << k) != 0 {
                            let p = d + vec3(0.5, -2. - k as f32 * 2., -0.03);
                            self.quad(
                                p,
                                p + Vec3::X * 5.,
                                p + vec3(5., 0.3, 0.),
                                p + Vec3::Y * 0.3,
                                light,
                            );
                        }
                    }
                }
            }
        }
        for i in (z as i32 - 65)..(z as i32 + 265).min(t.end() as i32 + 40) {
            let f = i as f32;
            if t.gap(f).is_some() {
                continue;
            }
            let a = vec3(t.x(f), 0., f);
            let b = vec3(t.x(f + 1.), 0., f + 1.);
            let w = t.width;
            let mut strip = |l: f32, r: f32, y: f32, col| {
                let u = vec3(l, y, 0.);
                let v = vec3(r, y, 0.);
                self.quad(a + u, a + v, b + v, b + u, col)
            };
            strip(-w, w, 0., 0x10132c);
            if i % 4 == 0 {
                strip(-w, w, 0.002, 0x161c39);
            }
            for j in -5..=5 {
                let x = j as f32 * w / 6.;
                strip(x, x + 0.042, 0.01, 0x264165);
            }
            let warning = t
                .gaps
                .iter()
                .any(|&(start, _)| (1..=16).contains(&(start - i)));
            for s in [-1., 1.] {
                strip(
                    w * s,
                    (w - 0.65) * s,
                    0.015,
                    if warning { 0xa03317 } else { 0x11618b },
                );
                strip(
                    w * s,
                    (w - 0.22) * s,
                    0.025,
                    if warning { GOLD } else { CY },
                );
                if i % 6 < 3 {
                    strip((w - 1.) * s, (w - 1.15) * s, 0.02, WHITE);
                }
            }
            if warning && i % 4 == 0 {
                strip(-w, w, 0.03, GOLD);
            }
            if f == t.end() {
                strip(-w, w, 0.04, WHITE);
            }
            if t.gap(f - 1.).is_some() {
                strip(-w, w, 0.04, PK);
                self.quad(
                    a - Vec3::X * w,
                    a + Vec3::X * w,
                    a + vec3(w, -1., 0.),
                    a + vec3(-w, -1., 0.),
                    0xbe125e,
                );
            }
            for side in [-1., 1.] {
                let edge = Vec3::X * w * side;
                self.quad(
                    a + edge,
                    b + edge,
                    b + edge - Vec3::Y * 1.3,
                    a + edge - Vec3::Y * 1.3,
                    0x211341,
                );
                self.quad(
                    a + edge - Vec3::Y,
                    b + edge - Vec3::Y,
                    b + edge - Vec3::Y * 1.1,
                    a + edge - Vec3::Y * 1.1,
                    PK,
                );
            }
            if i % 12 == 0 || f == t.end() {
                for s in [-1., 1.] {
                    let p = a + Vec3::X * w * s;
                    let v = Vec3::Y * if f == t.end() { 7. } else { 2. };
                    self.quad(p, p + Vec3::X * 0.17, p + v + Vec3::X * 0.17, p + v, PK);
                    if f == t.end() {
                        self.quad(p + v, a + v, a + v + Vec3::Y, p + v + Vec3::Y, WHITE);
                    }
                }
            }
        }
        for &(at, offset) in t.blocks {
            let z = at as f32;
            let p = vec3(t.x(z) + offset - 4., 0., z - 0.8);
            let w = Vec3::X * 8.;
            let h = Vec3::Y * 1.65;
            let d = Vec3::Z * 1.6;
            for (a, b) in [
                (p, p + w),
                (p + w, p + w + d),
                (p + w + d, p + d),
                (p + d, p),
            ] {
                self.quad(a, b, b + h, a + h, 0x481535);
                self.quad(a + h * 0.91, b + h * 0.91, b + h, a + h, PK);
            }
            self.quad(p + h, p + h + w, p + h + w + d, p + h + d, 0x981a3f);
            for i in 0..7 {
                let a = p + Vec3::X * (i as f32 + 0.1) - Vec3::Z * 0.02;
                let b = a + Vec3::X * 0.48;
                let v = vec3(0.8, 1.46, 0.);
                self.quad(a, b, b + v, a + v, GOLD);
            }
        }
        let world_len = self.data.len();
        let solid = (world_len / 8) as i32;
        for (n, car) in cars.iter().enumerate() {
            if n != id && car.finish.is_none() {
                self.ribbon(car, TINT[n], true);
            }
        }
        unsafe {
            self.capture(c.p + Vec3::Y * 0.83, viewport, solid, cars, id);
        }
        // Avoid filling the chase camera with a trailing driver's bonnet.
        let visible = |n: usize, car: &Car| {
            let delta = car.p - c.p;
            let behind = -delta.dot(forward);
            let lateral = delta.cross(forward).y.abs();
            n == id || (car.finish.is_none() && (cabin || !(behind > 2.5 && lateral < 2.4)))
        };
        self.data.truncate(world_len);
        self.draw(matrix, 1);
        unsafe {
            let g = &self.gl;
            for glass in [false, true] {
                if glass {
                    g.enable(gl::BLEND);
                    g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                    g.depth_mask(false);
                }
                for (n, car) in cars.iter().enumerate() {
                    if visible(n, car) {
                        self.draw_vehicle(car, n, false, glass);
                    }
                }
            }
            g.depth_mask(true);
            g.disable(gl::BLEND);
        }
        for (n, car) in cars.iter().enumerate() {
            if car.finish.is_none() && visible(n, car) {
                self.ribbon(car, TINT[n], n != id);
            }
        }
        self.draw(matrix, 4);
        unsafe {
            let g = &self.gl;
            g.bind_texture(gl::TEXTURE_2D, Some(self.scene));
            g.copy_tex_image_2d(gl::TEXTURE_2D, 0, gl::RGB, x, y, w, h, 0);
            g.generate_mipmap(gl::TEXTURE_2D);
        }
        self.rect(-1., -1., 2., 2., 0);
        self.draw(Mat4::IDENTITY, 5);
    }
    fn studio(&mut self, matrix: Mat4, eye: Vec3, c: &Car, id: usize, viewport: [i32; 4]) {
        let [x, y, w, h] = viewport;
        let reflect = vec3(1., -1., 1.);
        unsafe {
            let g = &self.gl;
            let loc = |n: &str| g.get_uniform_location(self.program, n);
            let show = |transform: Mat4, viewer: Vec3| {
                g.enable(gl::DEPTH_TEST);
                g.disable(gl::BLEND);
                g.uniform_matrix_4_f32_slice(
                    loc("matrix").as_ref(),
                    false,
                    &transform.to_cols_array(),
                );
                g.uniform_3_f32_slice(loc("eye").as_ref(), &viewer.to_array());
                self.draw_vehicle(c, id, false, false);
                g.enable(gl::BLEND);
                g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                g.depth_mask(false);
                self.draw_vehicle(c, id, false, true);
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
            g.uniform_3_f32_slice(loc("eye").as_ref(), &eye.to_array());
            g.uniform_3_f32_slice(loc("centre").as_ref(), &c.p.to_array());
            g.uniform_matrix_4_f32_slice(
                loc("inverseCamera").as_ref(),
                false,
                &matrix.inverse().to_cols_array(),
            );
        }
        self.rect(-1., -1., 2., 2., 0);
        self.draw(Mat4::IDENTITY, 9);
        unsafe {
            let g = &self.gl;
            g.uniform_matrix_4_f32_slice(
                g.get_uniform_location(self.program, "matrix").as_ref(),
                false,
                &matrix.to_cols_array(),
            );
            g.enable(gl::DEPTH_TEST);
            self.draw_vehicle(c, id, false, false);
            g.enable(gl::BLEND);
            g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
            g.depth_mask(false);
            self.draw_vehicle(c, id, false, true);
            g.depth_mask(true);
            g.disable(gl::BLEND);
            g.bind_texture(gl::TEXTURE_2D, Some(self.scene));
            g.copy_tex_image_2d(gl::TEXTURE_2D, 0, gl::RGB, x, y, w, h, 0);
            g.generate_mipmap(gl::TEXTURE_2D);
        }
        self.rect(-1., -1., 2., 2., 0);
        self.draw(Mat4::IDENTITY, 5);
    }
    fn ribbon(&mut self, c: &Car, color: u32, rival: bool) {
        if c.wait > 0. {
            return;
        }
        for side in [-1., 1.] {
            for wing in [false, true] {
                let mut last: Option<([Vec3; 2], f32, Vec3)> = None;
                for (i, sample) in c.trail.iter().enumerate() {
                    let strength = if wing {
                        sample.wing(side)
                    } else {
                        sample.power
                    };
                    let lifetime = if wing {
                        44.
                    } else if rival {
                        76. + strength * 86.
                    } else {
                        32. + strength * 45.
                    };
                    if (wing && i > 44) || (!rival && i > 78) {
                        break;
                    }
                    let age = i as f32 / lifetime;
                    let rot =
                        Quat::from_rotation_y(sample.yaw) * Quat::from_rotation_z(sample.bank);
                    let origin = if wing {
                        vehicle::TIP * vec3(side, 1., 1.) + Vec3::Y * sample.flap * 0.094
                    } else {
                        vehicle::ENGINE * vec3(side, 1., 1.)
                    };
                    let flare = if wing {
                        side * age * strength * 1.3
                    } else {
                        0.
                    };
                    let center = sample.p + Vec3::Y * 0.83 + rot * (origin + Vec3::X * flare);
                    let width = if wing {
                        0.08 + strength * 0.27
                    } else {
                        0.14 + strength * if rival { 0.34 } else { 0.32 }
                    };
                    let half = rot * Vec3::X * width * (1. + age * 0.25);
                    let linear = |tint: u32| {
                        vec3(
                            (tint >> 16) as f32,
                            ((tint >> 8) & 255) as f32,
                            (tint & 255) as f32,
                        ) / 255.
                    };
                    // Keep the team colour readable along the rival's entire wake.
                    let gold = if !sample.boost {
                        0.
                    } else if rival {
                        (1. - i as f32 / 37.).max(0.)
                    } else {
                        1.
                    };
                    let rgb = if wing {
                        linear(WHITE)
                    } else {
                        linear(color).lerp(linear(GOLD), gold)
                    } * strength
                        * if rival && !wing { 0.54 } else { 0.83 };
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
