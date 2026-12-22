//! CPU light binning for OpenGL 3.3. A cluster is one screen tile over
//! one logarithmic interval of positive camera depth.
use super::program::Program;
use super::*;

const NX: usize = 16;
const NY: usize = 9;
const NZ: usize = 16;
const COUNT: usize = NX * NY * NZ;
const ROW: usize = 1024;
pub(super) const FAR: f32 = 400.;

#[derive(Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Role {
    Headlamp,
    Tail,
    Underglow,
    Generic,
}
#[derive(Clone, Copy)]
pub(super) struct Light {
    pub owner: usize,
    pub up: Vec3,
    pub role: Role,
    pub resolution: u16,
    pub position: Vec3,
    pub direction: Vec3,
    pub intensity: Vec3,
    pub range: f32,
    pub inner: f32,
    pub outer: f32,
}
impl Light {
    #[cfg(test)]
    pub fn point(position: Vec3, intensity: Vec3, range: f32) -> Self {
        Self {
            owner: 0,
            up: Vec3::Y,
            role: Role::Generic,
            resolution: 0,
            position,
            direction: Vec3::ZERO,
            intensity,
            range,
            inner: 0.,
            outer: std::f32::consts::PI,
        }
    }
    fn packed(self) -> [[f32; 4]; 5] {
        [
            self.position.extend(self.range).to_array(),
            self.direction.extend(self.outer.cos()).to_array(),
            self.intensity.extend(self.inner.cos()).to_array(),
            self.up
                .extend((self.role == Role::Headlamp) as i32 as f32)
                .to_array(),
            [self.resolution as f32, 0., 0., 0.],
        ]
    }
}

#[derive(Default)]
struct Grid {
    cells: Vec<Vec<u32>>,
    indices: Vec<u32>,
}
impl Grid {
    fn build(&mut self, projection: Mat4, view: Mat4, near: f32, lights: &[Light]) {
        self.cells.resize_with(COUNT, Vec::new);
        for cell in &mut self.cells {
            cell.clear();
        }
        // Opposite signs of projection.x are valid for the mirrored race
        // camera and the conventional camera. Sort the tile bounds below.
        let ray = |x: usize, y: usize| {
            vec3(
                (2. * x as f32 / NX as f32 - 1.) / projection.x_axis.x,
                (2. * y as f32 / NY as f32 - 1.) / projection.y_axis.y,
                -1.,
            )
        };
        let depth = |i: usize| near * (FAR / near).powf(i as f32 / NZ as f32);
        // Transform each light only once, then reuse the cell bounds for
        // every light overlapping this depth interval.
        let camera_lights: Vec<_> = lights
            .iter()
            .map(|light| {
                let pos = view.transform_point3(light.position);
                let dir = view.transform_vector3(light.direction);
                (pos, dir, light.range, light.outer.sin_cos())
            })
            .collect();
        let mut active = Vec::with_capacity(lights.len());
        let mut front = near;
        for z in 0..NZ {
            let back = depth(z + 1);
            active.clear();
            for (id, &light) in camera_lights.iter().enumerate() {
                let (pos, _, range, _) = light;
                if -pos.z + range >= front && -pos.z - range <= back {
                    active.push((id as u32, light));
                }
            }
            if !active.is_empty() {
                for y in 0..NY {
                    for x in 0..NX {
                        let a = ray(x, y);
                        let b = ray(x + 1, y + 1);
                        let lo = (a * front).min(b * front).min(a * back).min(b * back);
                        let hi = (a * front).max(b * front).max(a * back).max(b * back);
                        let center = (lo + hi) * 0.5;
                        let radius = (hi - lo).length() * 0.5;
                        let cell = &mut self.cells[(z * NY + y) * NX + x];
                        for &(id, (pos, dir, range, (sin, cos))) in &active {
                            if pos.distance_squared(pos.clamp(lo, hi)) > range * range {
                                continue;
                            }
                            // Conservative cone vs. enclosing cluster sphere.
                            if dir != Vec3::ZERO {
                                let delta = center - pos;
                                let axial = dir.dot(delta);
                                let radial = (delta - dir * axial).length();
                                if axial < -radius || radial * cos - axial * sin > radius {
                                    continue;
                                }
                            }
                            cell.push(id);
                        }
                    }
                }
            }
            front = back;
        }
        // Two header words per cluster followed by variable-length lists.
        self.indices.clear();
        self.indices.resize(2 * COUNT, 0);
        for (i, ids) in self.cells.iter().enumerate() {
            self.indices[2 * i] = self.indices.len() as u32;
            self.indices[2 * i + 1] = ids.len() as u32;
            self.indices.extend_from_slice(ids);
        }
        self.indices
            .resize(self.indices.len().next_multiple_of(ROW), 0);
    }
}

pub(super) struct Clusters {
    grid: Grid,
    indices: gl::Texture,
    lights: gl::Texture,
}
impl Clusters {
    pub unsafe fn new(g: &gl::Context) -> Self {
        let make = |unit| {
            let texture = g.create_texture().unwrap();
            g.active_texture(unit);
            g.bind_texture(gl::TEXTURE_2D, Some(texture));
            for filter in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER] {
                g.tex_parameter_i32(gl::TEXTURE_2D, filter, gl::NEAREST as i32);
            }
            texture
        };
        let indices = make(gl::TEXTURE7);
        let lights = make(gl::TEXTURE8);
        g.active_texture(gl::TEXTURE0);
        Self {
            grid: Grid::default(),
            indices,
            lights,
        }
    }
    pub unsafe fn upload(
        &mut self,
        g: &gl::Context,
        projection: Mat4,
        view: Mat4,
        near: f32,
        lights: &[Light],
    ) {
        self.grid.build(projection, view, near, lights);
        let mut data: Vec<_> = lights.iter().map(|l| l.packed()).collect();
        if data.is_empty() {
            data.push([[0.; 4]; 5]);
        }
        g.active_texture(gl::TEXTURE7);
        g.bind_texture(gl::TEXTURE_2D, Some(self.indices));
        g.tex_image_2d(
            gl::TEXTURE_2D,
            0,
            gl::R32UI as i32,
            ROW as i32,
            (self.grid.indices.len() / ROW) as i32,
            0,
            gl::RED_INTEGER,
            gl::UNSIGNED_INT,
            gl::PixelUnpackData::Slice(Some(bytemuck::cast_slice(&self.grid.indices))),
        );
        g.active_texture(gl::TEXTURE8);
        g.bind_texture(gl::TEXTURE_2D, Some(self.lights));
        g.tex_image_2d(
            gl::TEXTURE_2D,
            0,
            gl::RGBA32F as i32,
            5,
            data.len() as i32,
            0,
            gl::RGBA,
            gl::FLOAT,
            gl::PixelUnpackData::Slice(Some(bytemuck::cast_slice(&data))),
        );
        g.active_texture(gl::TEXTURE0);
    }
    pub unsafe fn configure(g: &gl::Context, p: &Program, near: f32) {
        g.uniform_4_f32(p.loc("grid"), NX as f32, NY as f32, NZ as f32, near);
        g.uniform_1_f32(p.loc("sliceScale"), NZ as f32 / (FAR / near).ln());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(projection: Mat4, near: f32, position: Vec3) -> usize {
        let uv = projection.project_point3(position) * 0.5 + Vec3::splat(0.5);
        let x = (uv.x * NX as f32) as usize;
        let y = (uv.y * NY as f32) as usize;
        let z = ((-position.z / near).ln() * NZ as f32 / (FAR / near).ln()) as usize;
        (z * NY + y) * NX + x
    }

    #[test]
    fn clusters_follow_projection_and_do_not_reuse_lights() {
        let mut grid = Grid::default();
        for near in [0.035, 0.15] {
            for aspect in [0.89, 1.78] {
                for mirror in [1., -1.] {
                    let p = Mat4::from_scale(vec3(mirror, 1., 1.))
                        * Mat4::perspective_rh_gl(1., aspect, near, FAR);
                    let origin = vec3(3., 2., -12.);
                    let lights = vec![Light::point(origin, Vec3::ONE, 0.3); 80];
                    grid.build(p, Mat4::IDENTITY, near, &lights);
                    let i = cell(p, near, origin);
                    let start = grid.indices[2 * i] as usize;
                    assert_eq!(grid.indices[2 * i + 1], 80);
                    assert_eq!(grid.indices[start..start + 80], (0..80).collect::<Vec<_>>());
                    for outside in [vec3(-3., 2., -12.), origin * 5., vec3(3., -2., -12.)] {
                        assert!(grid.cells[cell(p, near, outside)].is_empty());
                    }
                    grid.build(p, Mat4::IDENTITY, near, &[]);
                    assert!(grid.indices[..COUNT * 2].chunks_exact(2).all(|v| v[1] == 0));
                }
            }
        }
    }

    #[test]
    fn cone_prunes_cells_and_keeps_visible_edges() {
        let mut grid = Grid::default();
        let near = 0.15;
        let p = Mat4::perspective_rh_gl(1., 1.8, near, FAR);
        let mut spot = Light::point(vec3(0., 0., -5.), Vec3::ONE, 60.);
        spot.outer = 0.24;
        spot.direction = Vec3::NEG_Z;
        let camera = Mat4::from_rotation_y(1.);
        spot.position = camera.transform_point3(spot.position);
        spot.direction = camera.transform_vector3(spot.direction);
        grid.build(p, camera.inverse(), near, &[spot]);
        for d in [0.01, 2., 10., 32., 58.] {
            for x in [-0.24, 0., 0.24] {
                assert_eq!(grid.cells[cell(p, near, vec3(x * d, 0., -5. - d))], [0]);
            }
        }
        assert!(grid.cells[cell(p, near, vec3(0., 0., -1.))].is_empty());
        assert!(grid.cells[cell(p, near, vec3(0., 0., -200.))].is_empty());
    }
}
