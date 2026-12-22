// Reuse the scene's uploaded triangles for all six directions. Transparent
// texels leave the distant sky to the analytic lighting model.
use super::*;

const SIZE: i32 = 128;
pub(super) struct Probe {
    pub(super) texture: gl::Texture,
    framebuffer: gl::Framebuffer,
}
impl Probe {
    pub(super) unsafe fn new(g: &gl::Context) -> Self {
        #[cfg(not(target_os = "emscripten"))]
        g.enable(gl::TEXTURE_CUBE_MAP_SEAMLESS);
        g.active_texture(gl::TEXTURE1);
        let texture = g.create_texture().unwrap();
        g.bind_texture(gl::TEXTURE_CUBE_MAP, Some(texture));
        for face in 0..6 {
            g.tex_image_2d(
                gl::TEXTURE_CUBE_MAP_POSITIVE_X + face,
                0,
                gl::RGBA8 as i32,
                SIZE,
                SIZE,
                0,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                gl::PixelUnpackData::Slice(None),
            );
        }
        for wrap in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T, gl::TEXTURE_WRAP_R] {
            g.tex_parameter_i32(gl::TEXTURE_CUBE_MAP, wrap, gl::CLAMP_TO_EDGE as i32);
        }
        g.tex_parameter_i32(
            gl::TEXTURE_CUBE_MAP,
            gl::TEXTURE_MIN_FILTER,
            gl::LINEAR_MIPMAP_LINEAR as i32,
        );
        let framebuffer = g.create_framebuffer().unwrap();
        g.bind_framebuffer(gl::FRAMEBUFFER, Some(framebuffer));
        let depth = g.create_renderbuffer().unwrap();
        g.bind_renderbuffer(gl::RENDERBUFFER, Some(depth));
        g.renderbuffer_storage(gl::RENDERBUFFER, gl::DEPTH_COMPONENT24, SIZE, SIZE);
        g.framebuffer_renderbuffer(
            gl::FRAMEBUFFER,
            gl::DEPTH_ATTACHMENT,
            gl::RENDERBUFFER,
            Some(depth),
        );
        g.bind_framebuffer(gl::FRAMEBUFFER, None);
        g.active_texture(gl::TEXTURE0);
        Self {
            texture,
            framebuffer,
        }
    }
}

impl Render {
    pub(super) unsafe fn capture(&self, origin: Vec3, cars: &[Car], local: usize) {
        let g = &self.gl;
        g.active_texture(gl::TEXTURE1);
        // Never sample a texture attached to the active draw target.
        g.bind_texture(gl::TEXTURE_CUBE_MAP, None);
        g.bind_framebuffer(gl::FRAMEBUFFER, Some(self.probes[local].framebuffer));
        g.viewport(0, 0, SIZE, SIZE);
        g.clear_color(0., 0., 0., 0.);
        g.enable(gl::DEPTH_TEST);
        g.buffer_data_u8_slice(
            gl::ARRAY_BUFFER,
            bytemuck::cast_slice(&self.data),
            gl::STREAM_DRAW,
        );
        let projection = Mat4::perspective_rh_gl(std::f32::consts::FRAC_PI_2, 1., 0.08, 340.);
        let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
        for (face, (dir, up)) in [(x, -y), (-x, -y), (y, z), (-y, -z), (z, -y), (-z, -y)]
            .into_iter()
            .enumerate()
        {
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_CUBE_MAP_POSITIVE_X + face as u32,
                Some(self.probes[local].texture),
                0,
            );
            debug_assert_eq!(
                g.check_framebuffer_status(gl::FRAMEBUFFER),
                gl::FRAMEBUFFER_COMPLETE
            );
            g.depth_mask(true);
            g.disable(gl::BLEND);
            g.clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
            let view = projection * Mat4::look_at_rh(origin, origin + dir, up);
            self.programs.flat.matrix(g, view);
            let pass = lod::View::new(view, SIZE);
            self.course.draw(g, self.stream, &pass, false);
            self.programs.probe.matrix(g, view);
            for (id, car) in cars.iter().enumerate() {
                if id == local || car.finish.is_some() {
                    continue;
                }
                if origin.distance_squared(car.p) < 60. * 60. && pass.car(car).is_some() {
                    // A nearby rival can straddle the probe. Always use its coarsest mesh.
                    self.draw_vehicle(car, id, &self.programs.probe, false, 0.);
                }
            }
            g.enable(gl::BLEND);
            g.blend_func(gl::SRC_ALPHA, gl::ONE);
            g.depth_mask(false);
            self.programs.trail.matrix(g, view);
            g.draw_arrays(gl::TRIANGLES, 0, (self.data.len() / 8) as i32);
        }
        g.depth_mask(true);
        g.disable(gl::BLEND);
        g.bind_framebuffer(gl::FRAMEBUFFER, None);

        // Drawing a rival resets the active texture unit to zero.
        g.active_texture(gl::TEXTURE1);
        g.bind_texture(gl::TEXTURE_CUBE_MAP, Some(self.probes[local].texture));
        g.generate_mipmap(gl::TEXTURE_CUBE_MAP);
        g.active_texture(gl::TEXTURE0);
    }
}
