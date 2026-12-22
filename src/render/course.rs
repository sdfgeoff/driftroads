use super::*;
use crate::track::Prop;
use std::cell::RefCell;

const SOLID: usize = 0;
const TRIM: usize = 1;
const FINE: usize = 2;
#[derive(Default)]
struct Chunk {
    center: Vec3,
    extent: Vec3,
    indices: [Vec<u32>; 3],
}
#[derive(Default)]
struct Builder {
    vertices: Vec<f32>,
    chunks: Vec<Chunk>,
    current: Chunk,
    start: usize,
}

pub(super) struct Course {
    track: Option<String>,
    vao: gl::VertexArray,
    buffer: gl::Buffer,
    chunks: Vec<Chunk>,
    indices: RefCell<Vec<u32>>,
}
impl Course {
    pub unsafe fn new(g: &gl::Context, stream: gl::VertexArray) -> Self {
        let vao = g.create_vertex_array().unwrap();
        g.bind_vertex_array(Some(vao));
        let buffer = g.create_buffer().unwrap();
        g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(g.create_buffer().unwrap()));
        g.bind_vertex_array(Some(stream));
        Self {
            track: None,
            vao,
            buffer,
            chunks: vec![],
            indices: RefCell::default(),
        }
    }
    pub unsafe fn ensure(
        &mut self,
        g: &gl::Context,
        t: &Track,
        stream: gl::VertexArray,
        stream_buffer: gl::Buffer,
    ) {
        if self.track.as_ref() == Some(&t.name) {
            return;
        }
        let mut builder = Builder::default();
        builder.build(t);
        self.chunks = builder.chunks;
        self.track = Some(t.name.clone());
        g.bind_vertex_array(Some(self.vao));
        g.bind_buffer(gl::ARRAY_BUFFER, Some(self.buffer));
        g.buffer_data_u8_slice(
            gl::ARRAY_BUFFER,
            bytemuck::cast_slice(&builder.vertices),
            gl::STATIC_DRAW,
        );
        for (i, n) in [3, 3, 2].into_iter().enumerate() {
            g.enable_vertex_attrib_array(i as u32);
            g.vertex_attrib_pointer_f32(i as u32, n, gl::FLOAT, false, 32, i as i32 * 12);
        }
        g.bind_vertex_array(Some(stream));
        g.bind_buffer(gl::ARRAY_BUFFER, Some(stream_buffer));
    }
    pub unsafe fn draw(
        &self,
        g: &gl::Context,
        stream: gl::VertexArray,
        pass: &lod::View,
        depth: bool,
    ) -> usize {
        let mut indices = self.indices.borrow_mut();
        collect(&self.chunks, pass, depth, &mut indices);
        if indices.is_empty() {
            return 0;
        }
        g.bind_vertex_array(Some(self.vao));
        g.buffer_data_u8_slice(
            gl::ELEMENT_ARRAY_BUFFER,
            bytemuck::cast_slice(indices.as_slice()),
            gl::STREAM_DRAW,
        );
        g.draw_elements(gl::TRIANGLES, indices.len() as i32, gl::UNSIGNED_INT, 0);
        g.bind_vertex_array(Some(stream));
        indices.len() / 3
    }
}
fn collect(chunks: &[Chunk], pass: &lod::View, depth: bool, indices: &mut Vec<u32>) {
    indices.clear();
    for chunk in chunks {
        if let Some(density) = pass.density(chunk.center, chunk.extent) {
            let level = if depth {
                SOLID
            } else if density >= 4. {
                FINE
            } else {
                TRIM
            };
            for list in &chunk.indices[..=level] {
                indices.extend_from_slice(list);
            }
        }
    }
}
impl Builder {
    fn finish(&mut self) {
        if self.start == self.vertices.len() {
            return;
        }
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        for v in self.vertices[self.start..].chunks_exact(8) {
            let p = Vec3::from_slice(v);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        self.current.center = (hi + lo) * 0.5;
        self.current.extent = (hi - lo) * 0.5;
        self.chunks.push(std::mem::take(&mut self.current));
        self.start = self.vertices.len();
    }
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: u32, detail: usize) {
        let first = (self.vertices.len() / 8) as u32;
        let rgb = vec3(
            (color >> 16) as f32,
            ((color >> 8) & 255) as f32,
            (color & 255) as f32,
        ) / 255.;
        for p in [a, b, c, d] {
            self.vertices.extend(p.to_array());
            self.vertices.extend(rgb.to_array());
            self.vertices.extend([-1., 0.]);
        }
        self.current.indices[detail].extend([0, 1, 2, 0, 2, 3].map(|n| first + n));
    }
    fn beam(&mut self, a: Vec3, b: Vec3, delta: Vec3, color: u32) {
        self.quad(a, b, b + delta, a + delta, color, SOLID);
    }
    fn strip(&mut self, a: Vec3, b: Vec3, delta: Vec3, color: u32, detail: usize) {
        self.quad(a, b, b + delta, a + delta, color, detail);
    }
    fn build(&mut self, t: &Track) {
        self.skyline(t);
        for &(f, prop) in &t.props {
            let w = t.width;
            match prop {
                Prop::Skyline => {}
                Prop::Beacon => {
                    for side in [f.right(), f.forward()] {
                        self.beam(f.p - side * 0.45, f.p + side * 0.45, f.up() * 16., 0x161032);
                        for i in 0..5 {
                            let point = f.p + f.up() * (10. + i as f32 * 1.3);
                            self.strip(
                                point - side * 0.67,
                                point + side * 0.67,
                                f.up() * 0.63,
                                if i % 2 == 0 { PK } else { CY },
                                TRIM,
                            );
                        }
                    }
                }
                Prop::Portal => {
                    for side in [-1., 1.] {
                        let a = f.point(side * w, 0.);
                        let b = f.point(side * (w - 4.), 12.);
                        self.beam(a, b, f.right() * side * 1.3, 0x19152f);
                        self.beam(b, f.point(0., 12.), f.up() * 1.3, 0x19152f);
                        self.beam(a, b, -f.right() * side * 0.2, CY);
                        self.beam(b, f.point(0., 12.), -f.up() * 0.2, PK);
                    }
                }
                Prop::Halo => {
                    for j in 0..3 {
                        let ring = Frame {
                            p: f.p + f.forward() * j as f32 * 6.,
                            ..f
                        };
                        for i in 0..48 {
                            let radial = |k: i32, r: f32| {
                                let a = k as f32 * std::f32::consts::TAU / 48.;
                                ring.point(r * a.cos(), r * a.sin() + 3.)
                            };
                            let r = w + 2.;
                            self.quad(
                                radial(i, r),
                                radial(i + 1, r),
                                radial(i + 1, r + 1.),
                                radial(i, r + 1.),
                                0x1d1637,
                                SOLID,
                            );
                            self.quad(
                                radial(i, r),
                                radial(i + 1, r),
                                radial(i + 1, r - 0.23),
                                radial(i, r - 0.23),
                                if j == 1 { PK } else { CY },
                                TRIM,
                            );
                        }
                    }
                }
            }
            self.finish();
        }
        // Cull spatially so returning and overhead pieces remain visible.
        for spans in t.road.chunks(8) {
            for span in spans {
                let (a, b, i) = (span.start, span.end, span.index);

                let w = t.width;
                let mut band = |l, r, y, color, detail| {
                    self.quad(
                        a.point(l, y),
                        a.point(r, y),
                        b.point(r, y),
                        b.point(l, y),
                        color,
                        detail,
                    );
                    let start = self.vertices.len() - 32;
                    for v in self.vertices[start..].chunks_exact_mut(8) {
                        v[6] = 1.;
                    }
                };
                band(
                    -w,
                    w,
                    0.,
                    if i % 4 == 0 { 0x161c39 } else { 0x10132c },
                    SOLID,
                );
                for j in -5..=5 {
                    let x = j as f32 * w / 6.;
                    band(x, x + 0.042, 0.01, 0x264165, FINE);
                }
                for side in [-1., 1.] {
                    band(w * side, (w - 0.65) * side, 0.015, 0x11618b, TRIM);
                    band(w * side, (w - 0.22) * side, 0.025, CY, TRIM);
                    if i % 6 < 3 {
                        band((w - 1.) * side, (w - 1.15) * side, 0.02, WHITE, TRIM);
                    }
                }
                let finish = span.finish;
                if finish {
                    band(-w, w, 0.04, WHITE, TRIM);
                }
                if span.landing {
                    self.beam(a.point(-w, 0.), a.point(w, 0.), -a.up(), PK);
                }
                for edge in [-w, w] {
                    self.quad(
                        a.point(edge, 0.),
                        b.point(edge, 0.),
                        b.point(edge, -1.3),
                        a.point(edge, -1.3),
                        0x211341,
                        SOLID,
                    );
                    self.quad(
                        a.point(edge, -1.),
                        b.point(edge, -1.),
                        b.point(edge, -1.1),
                        a.point(edge, -1.1),
                        PK,
                        TRIM,
                    );
                    if i % 12 == 0 || finish {
                        let h = if finish { 7. } else { 2. };
                        self.beam(a.point(edge, 0.), a.point(edge, h), a.right() * 0.17, PK);
                    }
                }
                if finish {
                    self.beam(a.point(-w, 7.), a.point(w, 7.), a.up(), WHITE);
                }
            }
            self.finish();
        }
        for &(at, offset) in &t.blocks {
            let f = t.at(at);
            let p = f.point(offset - 4., 0.) - f.forward() * 0.8;
            let w = f.right() * 8.;
            let h = f.up() * 1.65;
            let d = f.forward() * 1.6;
            for (a, b) in [
                (p, p + w),
                (p + w, p + w + d),
                (p + w + d, p + d),
                (p + d, p),
            ] {
                self.beam(a, b, h, 0x481535);
                self.strip(a + h * 0.91, b + h * 0.91, h * 0.09, PK, TRIM);
            }
            self.beam(p + h, p + h + w, d, 0x981a3f);
            for i in 0..7 {
                let a = p + f.right() * (i as f32 + 0.1) - f.forward() * 0.02;
                self.strip(
                    a,
                    a + f.right() * 0.48,
                    f.rot * vec3(0.8, 1.46, 0.),
                    GOLD,
                    TRIM,
                );
            }
            self.finish();
        }
    }
    fn skyline(&mut self, t: &Track) {
        for tower in &t.towers {
            let p = *tower;

            let right = Vec3::X * 11.;
            let depth = Vec3::Z * 11.;
            for (a, b) in [
                (p, p + right),
                (p + right, p + right + depth),
                (p + right + depth, p + depth),
                (p + depth, p),
            ] {
                self.beam(
                    a,
                    b,
                    -Vec3::Y * 165.,
                    if a.z == b.z { 0x090b23 } else { 0x140f31 },
                );
                let light = if p.y > 12. { 0xde296e } else { 0x128daa };
                self.strip(a, b, Vec3::Y * 0.22, light, TRIM);
                for k in 0..12 {
                    if (p.y as i32 + k) % 3 == 0 {
                        continue;
                    }
                    let v = Vec3::Y * (2. + k as f32 * 3.);
                    let front = (b - a).cross(Vec3::Y) * 0.005;
                    self.strip(
                        a.lerp(b, 0.1) - v - front,
                        a.lerp(b, 0.74) - v - front,
                        Vec3::Y * 0.33,
                        light,
                        FINE,
                    );
                }
            }
            self.beam(p, p + right, depth, 0x191638);
            self.finish();
        }
    }
}

#[test]
fn course_filters_geometry_by_pass_and_distance() {
    let mut b = Builder::default();
    for z in [-5., -120., 10.] {
        for detail in [SOLID, TRIM, FINE] {
            let a = vec3(0., 0., z);
            b.strip(a, a + Vec3::X, Vec3::Y, WHITE, detail);
        }
        b.finish();
    }
    let view = lod::View::new(Mat4::perspective_rh_gl(1., 1., 0.1, 400.), 128);
    let mut ids = vec![];
    collect(&b.chunks, &view, false, &mut ids);
    assert_eq!(ids.len(), (3 + 2) * 6);
    collect(&b.chunks, &view, true, &mut ids);
    assert_eq!(ids.len(), 2 * 6);
    assert!(ids.iter().all(|i| *i < 4 || (12..16).contains(i)));
}
