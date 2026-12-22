//! Small named shader programs. Shared snippets are expanded once at link time.
use super::*;
use std::collections::HashMap;

pub(super) struct Program {
    id: gl::Program,
    uniforms: HashMap<String, gl::UniformLocation>,
}
pub(super) struct Programs {
    pub car_depth: Program,
    pub world_depth: Program,
    pub sky: Program,
    pub studio: Program,
    pub world: Program,
    pub flat: Program,
    pub vehicle: Program,
    pub probe: Program,
    pub trail: Program,
    pub post: Program,
    pub hud: Program,
}
macro_rules! shader {
    ($file:literal) => {
        include_str!(concat!("../../assets/shaders/", $file))
    };
}
impl Programs {
    pub unsafe fn new(g: &gl::Context) -> Self {
        let stream = shader!("stream.vert");
        let mesh = shader!("vehicle.vert");
        macro_rules! link {
            ($vertex:expr,$file:literal) => {
                Program::link(g, $file, $vertex, shader!($file))
            };
        }
        Self {
            car_depth: link!(mesh, "depth.frag"),
            world_depth: link!(stream, "depth.frag"),
            sky: link!(stream, "sky.frag"),
            studio: link!(stream, "studio.frag"),
            world: link!(stream, "world.frag"),
            flat: link!(stream, "flat.frag"),
            vehicle: link!(mesh, "vehicle.frag"),
            probe: link!(mesh, "probe.frag"),
            trail: link!(stream, "trail.frag"),
            post: link!(stream, "post.frag"),
            hud: link!(stream, "hud.frag"),
        }
    }
}
impl Program {
    unsafe fn link(g: &gl::Context, name: &str, vertex: &str, fragment: &str) -> Self {
        let source = fragment
            .replace("#include \"surface.glsl\"", shader!("surface.glsl"))
            .replace("#include \"cluster.glsl\"", shader!("cluster.glsl"))
            .replace("#include \"sky.glsl\"", shader!("sky.glsl"));
        let id = g.create_program().unwrap();
        for (kind, src) in [
            (gl::VERTEX_SHADER, vertex),
            (gl::FRAGMENT_SHADER, source.as_str()),
        ] {
            let s = g.create_shader(kind).unwrap();
            #[cfg(target_os="emscripten")]
            let es = src.replace("#version 330 core", "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp usampler2D;\nprecision highp sampler2DShadow;");
            #[cfg(target_os = "emscripten")]
            let src = es.as_str();
            g.shader_source(s, src);
            g.compile_shader(s);
            assert!(
                g.get_shader_compile_status(s),
                "{name} shader {kind}: {}",
                g.get_shader_info_log(s)
            );
            g.attach_shader(id, s);
            g.delete_shader(s);
        }
        g.link_program(id);
        assert!(
            g.get_program_link_status(id),
            "{name}: {}",
            g.get_program_info_log(id)
        );
        let mut uniforms = HashMap::new();
        for i in 0..g.get_active_uniforms(id) {
            let u = g.get_active_uniform(id, i).unwrap();
            if let Some(location) = g.get_uniform_location(id, &u.name) {
                uniforms.insert(u.name, location);
            }
        }
        let p = Self { id, uniforms };
        p.bind(g);
        for (i, sampler) in [
            "tex",
            "probe",
            "albedoMap",
            "normalMap",
            "surfaceMap",
            "aoMap",
            "emissiveMap",
            "lightIndices",
            "lightData",
            "shadowAtlas",
        ]
        .iter()
        .enumerate()
        {
            if let Some(loc) = p.loc(sampler) {
                g.uniform_1_i32(Some(loc), i as i32);
            }
        }
        p
    }
    pub fn loc(&self, name: &str) -> Option<&gl::UniformLocation> {
        self.uniforms.get(name)
    }
    pub unsafe fn bind(&self, g: &gl::Context) {
        g.use_program(Some(self.id));
    }
    pub unsafe fn matrix(&self, g: &gl::Context, m: Mat4) {
        self.bind(g);
        g.uniform_matrix_4_f32_slice(self.loc("matrix"), false, &m.to_cols_array());
    }
    pub unsafe fn camera(&self, g: &gl::Context, viewport: [i32; 4], eye: Vec3) {
        self.bind(g);
        g.uniform_4_f32_slice(self.loc("screen"), &viewport.map(|v| v as f32));
        g.uniform_3_f32_slice(self.loc("eye"), &eye.to_array());
    }
    pub unsafe fn sky(&self, g: &gl::Context, sky: &crate::track::Sky) {
        for (name, value) in [
            ("zenith", &sky.zenith),
            ("horizon", &sky.horizon),
            ("sun", &sky.sun),
            ("halo", &sky.halo),
            ("lower", &sky.lower),
            ("upper", &sky.upper),
        ] {
            if let Some(loc) = self.loc(name) {
                g.uniform_3_f32_slice(Some(loc), value);
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Batch {
    Sky,
    Studio,
    World,
    Flat,
    Trail,
    Post,
    Hud,
}
impl Programs {
    pub unsafe fn batch(&self, g: &gl::Context, batch: Batch, matrix: Mat4) {
        use Batch::*;
        let shader = match batch {
            Sky => &self.sky,
            Studio => &self.studio,
            World => &self.world,
            Flat => &self.flat,
            Trail => &self.trail,
            Post => &self.post,
            Hud => &self.hud,
        };
        shader.matrix(g, matrix);
        if matches!(batch, Trail | Hud) {
            g.enable(gl::BLEND);
            g.blend_func(
                gl::SRC_ALPHA,
                if matches!(batch, Trail) {
                    gl::ONE
                } else {
                    gl::ONE_MINUS_SRC_ALPHA
                },
            );
        } else {
            g.disable(gl::BLEND);
        }
        g.depth_mask(!matches!(batch, Trail));
        if matches!(batch, World | Flat | Trail) {
            g.enable(gl::DEPTH_TEST)
        } else {
            g.disable(gl::DEPTH_TEST)
        }
    }
}
