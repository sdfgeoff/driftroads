// The GLB is static except for a handful of rigid parts. Bake the rest
// transforms on load, then move the hinges in the vertex shader.
use super::cluster::{Light, Role};
use super::*;
use glam::{Mat3, Vec4};
use std::collections::BTreeMap;

// Keep each body, paint swatch and trail sockets together in chassis order.
pub(super) struct Asset {
    pub glb: &'static [u8],
    // Optional (maximum pixels per metre, GLB), coarsest first.
    pub lods: &'static [(f32, &'static [u8])],
    pub paint: u32,
    pub engine: Vec3,
    pub tip: Vec3,
}
pub(super) static ASSETS: [Asset; CHASSIS.len()] = [
    Asset {
        lods: &[(24., include_bytes!("../../assets/fastback-lod.glb"))],
        glb: include_bytes!("../../assets/fastback.glb"),
        paint: 0x9352dc,
        engine: vec3(0.617, -0.201, -2.48),
        tip: vec3(0.968, 0.675, -2.404),
    },
    Asset {
        lods: &[(24., include_bytes!("../../assets/longbow-lod.glb"))],
        glb: include_bytes!("../../assets/longbow.glb"),
        paint: 0xec5325,
        engine: vec3(0.55, -0.17, -2.307),
        tip: vec3(1.098, 0.365, -2.134),
    },
    Asset {
        lods: &[(24., include_bytes!("../../assets/crossfire-lod.glb"))],
        glb: include_bytes!("../../assets/crossfire.glb"),
        paint: 0xffc600,
        engine: vec3(0.825, -0.154, -2.793),
        tip: vec3(1.11, 0.725, -2.585),
    },
    Asset {
        lods: &[(24., include_bytes!("../../assets/revenant-lod.glb"))],
        glb: include_bytes!("../../assets/revenant.glb"),
        paint: 0x811754,
        engine: vec3(0.1835, -0.183, -2.559),
        tip: vec3(1.035, 0.325, -2.487),
    },
    Asset {
        lods: &[(24., include_bytes!("../../assets/sundowner-lod.glb"))],
        glb: include_bytes!("../../assets/sundowner.glb"),
        paint: 0x2977bc,
        engine: vec3(0.602, -0.192, -2.59),
        tip: vec3(0.97, 0.482, -2.43),
    },
];
pub(super) const EYE: Vec3 = vec3(-0.43, 0.56, -0.095);
const PARTS: [&str; 9] = [
    "", "Door.L", "Door.R", "Lamp.L", "Lamp.R", "Steering", "Wing", "Needle.L", "Needle.R",
];
const STRIDE: usize = 23;

#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Maps {
    glass: bool,
    images: [Option<usize>; 5],
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct LampOptions {
    role: Role,
    shadow_resolution: u16,
}
struct Lamp {
    part: usize,
    light: Light,
}
impl Lamp {
    fn placed(&self, base: Mat4, pivot: Vec3, deployment: f32) -> Light {
        let pose = base
            * hinge(
                pivot,
                if matches!(self.part, 3 | 4) {
                    lamp_rotation(deployment)
                } else {
                    Quat::IDENTITY
                },
            );
        let mut light = self.light;
        light.up = base.transform_vector3(Vec3::Y);
        light.position = pose.transform_point3(light.position);
        light.direction = pose.transform_vector3(light.direction).normalize();
        let t = ((deployment - 0.55) / 0.4).clamp(0., 1.);
        if light.role == Role::Headlamp {
            light.intensity *= t * t * (3. - 2. * t);
        }
        if light.role == Role::Underglow {
            light.up = base.transform_vector3(Vec3::Z);
        }
        light
    }
}
fn wing_rotation(flap: f32) -> Quat {
    Quat::from_rotation_x(flap * 19f32.to_radians())
}
fn lamp_rotation(open: f32) -> Quat {
    Quat::from_rotation_x(open * -28f32.to_radians())
}
fn hinge(pivot: Vec3, rotation: Quat) -> Mat4 {
    Mat4::from_translation(pivot) * Mat4::from_quat(rotation) * Mat4::from_translation(-pivot)
}
struct Mesh {
    vertices: Vec<f32>,
    groups: BTreeMap<Maps, Vec<u32>>,
    pivots: [Vec3; PARTS.len()],
    lamps: Vec<Lamp>,
    found: [bool; PARTS.len()],
}
impl Mesh {
    fn load(file: &gltf::Gltf) -> Self {
        let mut result = Self {
            lamps: vec![],
            vertices: vec![],
            groups: BTreeMap::new(),
            pivots: [Vec3::ZERO; PARTS.len()],
            found: [false; PARTS.len()],
        };
        let scene = file
            .default_scene()
            .or_else(|| file.scenes().next())
            .expect("vehicle scene");
        for node in scene.nodes() {
            result.visit(node, Mat4::IDENTITY, 0, file.blob.as_deref().unwrap());
        }
        if result.found[5] {
            result.digits();
        }
        result
    }
    fn visit(&mut self, node: gltf::Node, parent: Mat4, parent_part: usize, bin: &[u8]) {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        let normals = Mat3::from_mat4(world).inverse().transpose();
        let name = node.name().unwrap_or("");
        let part = if let Some(id) = PARTS.iter().position(|&p| p == name && !p.is_empty()) {
            self.pivots[id] = world.transform_point3(Vec3::ZERO);
            self.found[id] = true;
            id
        } else {
            parent_part
        };
        if let Some(source) = node.light() {
            use gltf::khr_lights_punctual::Kind;
            if let Kind::Spot {
                inner_cone_angle,
                outer_cone_angle,
            } = source.kind()
            {
                let options = source
                    .extras()
                    .as_ref()
                    .map(|raw| {
                        serde_json::from_str::<LampOptions>(raw.get()).expect("light extras")
                    })
                    .unwrap_or(LampOptions {
                        role: Role::Generic,
                        shadow_resolution: 0,
                    });
                assert!(matches!(options.shadow_resolution, 0 | 64 | 128 | 256));
                self.lamps.push(Lamp {
                    part,
                    light: Light {
                        owner: 0,
                        up: Vec3::Y,
                        role: options.role,
                        resolution: options.shadow_resolution,
                        position: world.transform_point3(Vec3::ZERO),
                        direction: world.transform_vector3(Vec3::NEG_Z).normalize(),
                        intensity: Vec3::from_array(source.color()) * source.intensity(),
                        range: source.range().unwrap_or(cluster::FAR),
                        inner: inner_cone_angle,
                        outer: outer_cone_angle,
                    },
                });
            }
        }
        for child in node.children() {
            self.visit(child, world, part, bin);
        }
        let Some(mesh) = node.mesh() else { return };
        for prim in mesh.primitives() {
            assert_eq!(prim.mode(), gltf::mesh::Mode::Triangles);
            let mat = prim.material();
            let label = mat.name().unwrap_or("");
            let pbr = mat.pbr_metallic_roughness();
            let base = pbr.base_color_factor();
            let emission =
                Vec3::from_array(mat.emissive_factor()) * mat.emissive_strength().unwrap_or(1.);
            let special = if label == "Body chequers" {
                9
            } else if label == "Body colour" {
                8
            } else {
                [
                    "Paint",
                    "Headlight",
                    "Tail",
                    "Jet",
                    "Stripe",
                    "Glass",
                    "Dash",
                ]
                .iter()
                .position(|p| label.starts_with(p))
                .map_or(0, |i| i + 1)
            };
            let maps = Maps {
                glass: mat.alpha_mode() == gltf::material::AlphaMode::Blend
                    || label.starts_with("Glass"),
                images: [
                    pbr.base_color_texture()
                        .map(|t| t.texture().source().index()),
                    mat.normal_texture().map(|t| t.texture().source().index()),
                    pbr.metallic_roughness_texture()
                        .map(|t| t.texture().source().index()),
                    mat.occlusion_texture()
                        .map(|t| t.texture().source().index()),
                    mat.emissive_texture().map(|t| t.texture().source().index()),
                ],
            };
            let read = prim.reader(|_| Some(bin));
            let pos = read.read_positions().unwrap();
            let count = pos.len() as u32;
            let n = read.read_normals().expect("normal data");
            let mut tangents = read.read_tangents();
            let mut uv = read.read_tex_coords(0).map(|uv| uv.into_f32());
            assert!(
                uv.is_some() || maps.images.iter().all(Option::is_none),
                "missing UVs on {name}"
            );
            let first = (self.vertices.len() / STRIDE) as u32;
            for (p, n) in pos.zip(n) {
                let point = world.transform_point3(Vec3::from_array(p));
                let normal = (normals * Vec3::from_array(n)).normalize_or_zero();
                self.vertices.extend(point.to_array());
                self.vertices.extend_from_slice(&base[..3]);
                self.vertices
                    .extend([pbr.roughness_factor(), pbr.metallic_factor()]);
                self.vertices.extend(normal.to_array());
                self.vertices
                    .extend(uv.as_mut().and_then(Iterator::next).unwrap_or_default());
                self.vertices.extend(emission.to_array());
                self.vertices.extend([part as f32, special as f32, base[3]]);
                let t = Vec4::from_array(
                    tangents
                        .as_mut()
                        .and_then(Iterator::next)
                        .unwrap_or_default(),
                );
                self.vertices.extend(
                    world
                        .transform_vector3(t.truncate())
                        .normalize_or_zero()
                        .extend(t.w)
                        .to_array(),
                );
            }
            let out = self.groups.entry(maps).or_default();
            if let Some(indices) = read.read_indices() {
                out.extend(indices.into_u32().map(|i| first + i));
            } else {
                out.extend(first..first + count);
            }
        }
    }
    // Individual LED bars on the driver's display. The shader selects the
    // illuminated segments from the live vehicle speed.
    fn digits(&mut self) {
        let out = self.groups.entry(Maps::default()).or_default();
        for digit in 0..3 {
            for (bar, (x, y, horizontal)) in [
                (0., 1., true),
                (1., 0.5, false),
                (1., -0.5, false),
                (0., -1., true),
                (-1., -0.5, false),
                (-1., 0.5, false),
                (0., 0., true),
            ]
            .into_iter()
            .enumerate()
            {
                let first = (self.vertices.len() / STRIDE) as u32;
                let (w, h) = if horizontal {
                    (0.0135, 0.0027)
                } else {
                    (0.0027, 0.012)
                };
                for (u, v) in [(-w, -h), (w, -h), (w, h), (-w, h)] {
                    self.vertices.extend([
                        -0.43 + 0.86 * ((digit as f32 - 1.) * 0.052 + x * 0.016 + u),
                        0.3837 + (y * 0.031 + v) * 0.925,
                        0.5335,
                        0.,
                        0.,
                        0.,
                        0.8,
                        0.,
                        0.,
                        0.,
                        -1.,
                        0.,
                        0.,
                        0.,
                        0.,
                        0.,
                        0.,
                        (10 + digit * 7 + bar) as f32,
                        1.,
                        0.,
                        0.,
                        0.,
                        0.,
                    ]);
                }
                out.extend([0, 2, 1, 0, 3, 2].map(|i| first + i));
            }
        }
    }
}

struct Batch {
    textures: [gl::Texture; 5],
    glass: bool,
    offset: i32,
    count: i32,
}
pub(super) struct Models {
    primary: Model,
    levels: Vec<(f32, Model)>,
}
impl Models {
    pub(super) fn wing_tip(&self, tip: Vec3, flap: f32) -> Vec3 {
        let pivot = self.primary.pivots[6];
        if pivot == Vec3::ZERO {
            return tip;
        }
        pivot + wing_rotation(flap) * (tip - pivot)
    }
    pub(super) unsafe fn load(g: &gl::Context, asset: &Asset) -> Self {
        assert!(asset.lods.windows(2).all(|w| w[0].0 < w[1].0));
        Self {
            primary: Model::load(g, asset.glb),
            levels: asset
                .lods
                .iter()
                .map(|&(max, bytes)| (max, Model::load(g, bytes)))
                .collect(),
        }
    }
    fn at(&self, density: f32) -> &Model {
        select(&self.primary, &self.levels, density)
    }
}
fn select<'a, T>(primary: &'a T, levels: &'a [(f32, T)], density: f32) -> &'a T {
    levels
        .iter()
        .find(|(max, _)| density <= *max)
        .map_or(primary, |(_, m)| m)
}
#[test]
fn chooses_coarsest_sufficient_asset() {
    let levels = [(5., 2), (20., 1)];
    for (pixels, level) in [(1., 2), (5., 2), (6., 1), (21., 0)] {
        assert_eq!(*select(&0, &levels, pixels), level);
    }
    assert_eq!(*select(&0, &[], 1.), 0);
}
pub(super) struct Model {
    vao: gl::VertexArray,
    batches: Vec<Batch>,
    pivots: [Vec3; PARTS.len()],
    lamps: Vec<Lamp>,
}
unsafe fn texture(g: &gl::Context, w: u32, h: u32, data: &[u8], srgb: bool) -> gl::Texture {
    let id = g.create_texture().unwrap();
    g.bind_texture(gl::TEXTURE_2D, Some(id));
    let format = if srgb { gl::SRGB8_ALPHA8 } else { gl::RGBA8 };
    g.tex_image_2d(
        gl::TEXTURE_2D,
        0,
        format as i32,
        w as i32,
        h as i32,
        0,
        gl::RGBA,
        gl::UNSIGNED_BYTE,
        gl::PixelUnpackData::Slice(Some(data)),
    );
    g.generate_mipmap(gl::TEXTURE_2D);
    g.tex_parameter_i32(
        gl::TEXTURE_2D,
        gl::TEXTURE_MIN_FILTER,
        gl::LINEAR_MIPMAP_LINEAR as i32,
    );
    id
}
impl Model {
    pub(super) unsafe fn load(g: &gl::Context, bytes: &[u8]) -> Self {
        let file = gltf::Gltf::from_slice(bytes).expect("invalid car GLB");
        let model = Mesh::load(&file);
        let data = file.blob.as_deref().unwrap();
        let mut textures = BTreeMap::new();
        let white = texture(g, 1, 1, &[255; 4], false);
        let flat = texture(g, 1, 1, &[128, 128, 255, 255], false);
        let mut indices = vec![];
        let mut batches = vec![];
        for (maps, triangles) in model.groups {
            let mut slots = [white, flat, white, white, white];
            for (i, source) in maps.images.into_iter().enumerate() {
                let Some(source) = source else { continue };
                let srgb = matches!(i, 0 | 4);
                slots[i] = *textures.entry((source, srgb)).or_insert_with(|| {
                    let gltf::image::Source::View { view, .. } =
                        file.images().nth(source).unwrap().source()
                    else {
                        panic!("expected packed GLB textures")
                    };
                    let img = image::load_from_memory(
                        &data[view.offset()..view.offset() + view.length()],
                    )
                    .unwrap()
                    .into_rgba8();
                    texture(g, img.width(), img.height(), &img, srgb)
                });
            }
            batches.push(Batch {
                textures: slots,
                glass: maps.glass,
                offset: (indices.len() * 4) as i32,
                count: triangles.len() as i32,
            });
            indices.extend(triangles);
        }
        let vao = g.create_vertex_array().unwrap();
        g.bind_vertex_array(Some(vao));
        for (target, bytes) in [
            (gl::ARRAY_BUFFER, bytemuck::cast_slice(&model.vertices)),
            (gl::ELEMENT_ARRAY_BUFFER, bytemuck::cast_slice(&indices)),
        ] {
            g.bind_buffer(target, Some(g.create_buffer().unwrap()));
            g.buffer_data_u8_slice(target, bytes, gl::STATIC_DRAW);
        }
        let mut offset = 0;
        for (i, size) in [3, 3, 2, 3, 2, 3, 3, 4].into_iter().enumerate() {
            g.enable_vertex_attrib_array(i as u32);
            g.vertex_attrib_pointer_f32(
                i as u32,
                size,
                gl::FLOAT,
                false,
                4 * STRIDE as i32,
                offset,
            );
            offset += size * 4;
        }
        Self {
            vao,
            batches,
            pivots: model.pivots,
            lamps: model.lamps,
        }
    }
}
impl Render {
    pub(super) fn lights(&self, cars: &[Car], local: usize, studio: bool) -> Vec<Light> {
        let mut lights = Vec::new();
        for (id, c) in cars.iter().enumerate() {
            if c.exploded || (studio && id != local) || (!studio && c.finish.is_some()) {
                continue;
            }
            let base = car_matrix(c);
            let model = &self.models[self.rig.model[id]].primary;
            for lamp in &model.lamps {
                let mut light = lamp.placed(base, model.pivots[lamp.part], self.rig.lamps);
                match light.role {
                    Role::Tail if c.braking => light.intensity *= 7.5,
                    Role::Underglow if studio => continue,
                    Role::Underglow => {
                        let tint = TINT[id];
                        light.intensity *= vec3(
                            (tint >> 16) as f32,
                            ((tint >> 8) & 255) as f32,
                            (tint & 255) as f32,
                        ) / 255.;
                    }
                    _ => {}
                }
                if light.intensity.length_squared() > 0. {
                    light.owner = id;
                    lights.push(light);
                }
            }
        }
        lights
    }
    pub(super) unsafe fn draw_vehicle(
        &self,
        c: &Car,
        id: usize,
        shader: &program::Program,
        glass: bool,
        density: f32,
    ) {
        let g = &self.gl;
        let rig = &self.rig;
        let model = self.models[rig.model[id]].at(density);
        shader.bind(g);
        let base = car_matrix(c);
        let rotations = [
            Quat::IDENTITY,
            Quat::from_rotation_y(rig.doors[0] * 62f32.to_radians()),
            Quat::from_rotation_y(-rig.doors[1] * 62f32.to_radians()),
            lamp_rotation(rig.lamps),
            lamp_rotation(rig.lamps),
            Quat::from_rotation_z(-c.wheel * 0.54),
            wing_rotation(c.flap),
            Quat::from_rotation_z((130. - 260. * (c.speed() / 360.).min(1.)).to_radians()),
            Quat::from_rotation_z((130. - 260. * c.charge / 4.).to_radians()),
        ];
        let pose = std::array::from_fn::<_, { PARTS.len() }, _>(|i| {
            let pivot = model.pivots[i];
            (base * hinge(pivot, rotations[i])).to_cols_array()
        });
        g.uniform_matrix_4_f32_slice(shader.loc("pose[0]"), false, pose.as_flattened());
        let info = Vec4::new(id as f32, rig.lamps, c.thrust, c.speed().round());
        g.uniform_4_f32_slice(shader.loc("driver"), &info.to_array());
        g.uniform_1_i32(shader.loc("finish"), self.rig.paint[id] as i32);
        g.uniform_2_f32(
            shader.loc("signals"),
            c.braking as i32 as f32,
            (c.boost > 0.) as i32 as f32,
        );
        g.bind_vertex_array(Some(model.vao));
        for b in &model.batches {
            if b.glass != glass {
                continue;
            }
            if shader.loc("albedoMap").is_some() {
                for (i, &texture) in b.textures.iter().enumerate() {
                    g.active_texture(gl::TEXTURE2 + i as u32);
                    g.bind_texture(gl::TEXTURE_2D, Some(texture));
                }
            }
            g.draw_elements(gl::TRIANGLES, b.count, gl::UNSIGNED_INT, b.offset);
        }
        g.active_texture(gl::TEXTURE0);
        g.bind_vertex_array(Some(self.stream));
    }
}
pub(super) fn car_matrix(c: &Car) -> Mat4 {
    Mat4::from_rotation_translation(c.rotation(), c.p + c.road.up() * 0.83)
}

#[test]
fn glb_import_preserves_pivots_indices_and_all_surface_maps() {
    let glb = gltf::Gltf::from_slice(ASSETS[0].glb).unwrap();
    let model = Mesh::load(&glb);
    assert!(model.found[1..].iter().all(|v| *v));
    for socket in [ASSETS[0].tip, ASSETS[0].engine] {
        assert!(model
            .vertices
            .chunks_exact(STRIDE)
            .any(|v| Vec3::from_slice(v).distance(socket) < 0.04));
    }
    assert!(model.pivots[1].x < 0. && model.pivots[2].x > 0.);
    assert!(model.pivots[3].z > 1. && model.pivots[4].z > 1.);
    assert!(model.groups.keys().any(|g| g.glass));
    assert!(model
        .groups
        .keys()
        .any(|g| g.images[..4].iter().all(Option::is_some)));
    assert_eq!(model.vertices.len() % STRIDE, 0);
    assert!(model.vertices.iter().all(|x| x.is_finite()));
    let n = model.vertices.len() / STRIDE;
    for group in model.groups.values() {
        assert_eq!(group.len() % 3, 0);
        assert!(group.iter().all(|i| (*i as usize) < n));
    }
}

#[test]
fn road_contact_matches_closed_bodywork() {
    for (chassis, asset) in CHASSIS.iter().zip(&ASSETS) {
        let mesh = Mesh::load(&gltf::Gltf::from_slice(asset.glb).unwrap());
        let mut bounds = Vec3::ZERO;
        for vertex in mesh.vertices.chunks_exact(STRIDE) {
            let p = Vec3::from_slice(vertex);
            bounds = bounds.max(vec3(p.x.abs(), -p.z, p.z));
        }
        let footprint = Vec3::from_array(chassis.footprint);
        // Allow rounding the authored dimensions to the nearest centimetre.
        assert!(
            bounds.abs_diff_eq(footprint, 0.006),
            "{} has exterior {bounds:?} but uses {footprint:?} for road contact",
            chassis.name
        );
    }
}

#[test]
fn reflection_meshes_preserve_exterior_rigs() {
    for asset in &ASSETS {
        let main = Mesh::load(&gltf::Gltf::from_slice(asset.glb).unwrap());
        assert!([1, 2, 5, 7, 8].into_iter().all(|i| main.found[i]));
        let bytes = *select(&asset.glb, asset.lods, 0.);
        let proxy = Mesh::load(&gltf::Gltf::from_slice(bytes).unwrap());
        let indices = |model: &Mesh| model.groups.values().map(Vec::len).sum::<usize>();
        assert!(indices(&proxy) * 4 < indices(&main));
        assert!(proxy.vertices.iter().all(|x| x.is_finite()));
        assert!(proxy
            .groups
            .keys()
            .all(|m| !m.glass && m.images.iter().all(Option::is_none)));
        for i in [1, 2, 3, 4, 6] {
            assert_eq!(proxy.found[i], main.found[i]);
            assert_eq!(proxy.pivots[i], main.pivots[i]);
        }
        assert_eq!(proxy.lamps.len(), main.lamps.len());
        for lamp in &main.lamps {
            assert!(proxy
                .lamps
                .iter()
                .any(|l| l.part == lamp.part && l.light.role == lamp.light.role));
        }
    }
}

#[test]
fn siblings_have_live_lights_paint_and_matching_trail_sockets() {
    for (index, asset) in ASSETS.iter().enumerate().skip(1) {
        let model = Mesh::load(&gltf::Gltf::from_slice(asset.glb).unwrap());
        let popup = matches!(index, 2 | 4);
        assert_eq!(model.found[3..5], [popup; 2]);
        let vertices = model.vertices.chunks_exact(STRIDE);
        for material in [2, 3, 4, 8] {
            assert!(vertices.clone().any(|v| v[17] == material as f32));
        }
        for socket in [asset.engine, asset.tip] {
            assert!(vertices
                .clone()
                .any(|v| Vec3::from_slice(v).distance(socket) < 0.19));
        }
    }
}

#[test]
fn asset_headlights_follow_hinges_and_car_orientation() {
    let base = Mat4::from_rotation_translation(
        Quat::from_rotation_z(std::f32::consts::PI),
        vec3(4., 9., -10.),
    );
    for (index, asset) in ASSETS.iter().enumerate() {
        let file = gltf::Gltf::from_slice(asset.glb).unwrap();
        let mesh = Mesh::load(&file);
        let glow = mesh
            .lamps
            .iter()
            .find(|lamp| lamp.light.role == Role::Underglow)
            .unwrap();
        assert_eq!(glow.light.resolution, 0);
        assert_eq!(glow.light.range, 2.);
        let tails: Vec<_> = mesh
            .lamps
            .iter()
            .filter(|l| l.light.role == Role::Tail)
            .collect();
        assert_eq!(tails.len(), 2);
        for tail in tails {
            assert_eq!(tail.light.resolution, 0);
            assert!(tail.light.position.z < -1.5 && tail.light.direction.z < -0.9);
        }
        let lamps: Vec<_> = mesh
            .lamps
            .iter()
            .filter(|l| l.light.role == Role::Headlamp)
            .collect();
        let popup = matches!(index, 0 | 2 | 4);
        assert_eq!(lamps.len(), if popup { 2 } else { 4 });
        let mut sum = 0.;
        for lamp in lamps {
            assert_eq!(lamp.light.resolution, 256);
            let pivot = mesh.pivots[lamp.part];
            let off = lamp.placed(Mat4::IDENTITY, pivot, 0.);
            let on = lamp.placed(Mat4::IDENTITY, pivot, 1.);
            assert_eq!(off.intensity, Vec3::ZERO);
            assert_eq!(on.position.y - off.position.y > 0.1, popup);
            assert!(on.position.z > 1.9 && on.position.x.abs() > 0.4);
            assert!(
                (on.direction.y + 1f32.to_radians().sin()).abs() < 0.0001 && on.direction.z > 0.999
            );
            let inverted = lamp.placed(base, pivot, 1.);
            assert!(inverted.direction.y > 0.);
            assert!(inverted
                .position
                .abs_diff_eq(base.transform_point3(on.position), 0.0001));
            assert!(on.inner < on.outer && on.range > 0.);
            sum += on.intensity.z;
        }
        assert!((sum - 4800.).abs() < 0.01);
    }
}

#[test]
fn face_culling_keeps_straddling_cars() {
    let mut car = Car::new(0.);
    let projection = Mat4::perspective_rh_gl(std::f32::consts::FRAC_PI_2, 1., 0.08, 60.);
    for mirror in [1., -1.] {
        let camera = Mat4::from_scale(vec3(mirror, 1., 1.)) * projection;
        for (x, z, visible) in [
            (0., -10., true),
            (11., -10., true),
            (20., -10., false),
            (0., 10., false),
            (0., -70., false),
        ] {
            car.p = vec3(x, 0., z);
            assert_eq!(lod::View::new(camera, 128).car(&car).is_some(), visible);
        }
    }
}
