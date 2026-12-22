//! A CPU visibility query shared by camera, light and cubemap passes.
// A perspective view loses pixels per metre with distance. Orthographic
// sun views retain the same density everywhere inside their clip volume.
use super::*;
use glam::Vec4;

const CAR_EXTENT: Vec3 = vec3(1.5, 1.15, 2.85);

// A square spot frustum includes areas outside the circular beam. Test
// range against the nearest box point, then a tangent plane of the cone.
#[derive(Clone, Copy)]
struct Cone {
    position: Vec3,
    axis: Vec3,
    radius2: f32,
    sin: f32,
    cos: f32,
}
impl Cone {
    fn new(light: &cluster::Light) -> Self {
        let (sin, cos) = light.outer.sin_cos();
        Self {
            position: light.position,
            axis: light.direction,
            radius2: light.range * light.range,
            sin,
            cos,
        }
    }
    fn overlaps(self, center: Vec3, extent: Vec3) -> bool {
        let p = self.position - center;
        if p.distance_squared(p.clamp(-extent, extent)) > self.radius2 {
            return false;
        }
        let radial = (self.axis * p.dot(self.axis) - p).normalize_or_zero();
        let normal = radial * self.cos - self.axis * self.sin;
        (-p).dot(normal) <= extent.dot(normal.abs())
    }
}
pub(super) struct View {
    matrix: Mat4,
    cone: Option<Cone>,
    planes: [Vec4; 6],
    scale: f32,
}
impl View {
    pub fn new(matrix: Mat4, height: i32) -> Self {
        Self::with_scale(
            matrix,
            matrix.row(1).truncate().length() * height as f32 * 0.5,
        )
    }
    pub fn light(matrix: Mat4, height: i32, spot: Option<&cluster::Light>) -> Self {
        Self {
            cone: spot.map(Cone::new),
            ..Self::new(matrix, height)
        }
    }
    fn with_scale(matrix: Mat4, scale: f32) -> Self {
        let w = matrix.row(3);
        let planes =
            std::array::from_fn(|i| w + matrix.row(i / 2) * if i % 2 == 0 { 1. } else { -1. });
        Self {
            matrix,
            planes,
            cone: None,
            scale,
        }
    }
    // Use the nearest depth so a box straddling the eye stays detailed.
    pub fn density(&self, center: Vec3, extent: Vec3) -> Option<f32> {
        if self.cone.is_some_and(|c| !c.overlaps(center, extent)) {
            return None;
        }
        let p = center.extend(1.);
        for plane in self.planes {
            if plane.dot(p) + plane.truncate().abs().dot(extent) < 0. {
                return None;
            }
        }
        let w = self.matrix.row(3);
        let nearest = w.dot(p) - w.truncate().abs().dot(extent);
        Some(self.scale / nearest.max(0.001))
    }
    pub fn car(&self, c: &Car) -> Option<f32> {
        if c.exploded {
            return None;
        }
        // Evaluate in car space to keep the box tight through banks and loops.
        let pose = vehicle::car_matrix(c);
        let mut local = Self::with_scale(self.matrix * pose, self.scale);
        if let Some(cone) = self.cone {
            let inv = pose.inverse();
            local.cone = Some(Cone {
                position: inv.transform_point3(cone.position),
                axis: inv.transform_vector3(cone.axis),
                ..cone
            });
        }
        local.density(Vec3::ZERO, CAR_EXTENT)
    }
}

#[test]
fn perspective_distance_and_orthographic_density() {
    let extent = Vec3::ONE;
    let near = Vec3::NEG_Z * 10.;
    let far = near * 2.;
    for matrix in [
        Mat4::perspective_rh_gl(1., 1., 0.1, 50.),
        Mat4::orthographic_rh_gl(-10., 10., -10., 10., 0.1, 50.),
    ] {
        let v = View::new(matrix, 256);
        let a = v.density(near, extent).unwrap();
        let b = v.density(far, extent).unwrap();
        assert_eq!(a > b, matrix.w_axis.w == 0.);
        assert!(v.density(-near, extent).is_none());
        assert!(v.density(far * 3., extent).is_none());
        assert!(v.density(near + Vec3::X * 40., extent).is_none());
    }
}

#[test]
fn cone_culling_respects_range_and_partial_overlap() {
    let car = Car::new(0.);
    let center = vehicle::car_matrix(&car).transform_point3(Vec3::ZERO);
    let mut spot = cluster::Light::point(center - Vec3::Z * 10., Vec3::ONE, 20.);
    spot.direction = Vec3::Z;
    spot.outer = 0.1;
    assert!(Cone::new(&spot).overlaps(center, CAR_EXTENT));
    spot.position.x += 2.;
    assert!(Cone::new(&spot).overlaps(center, CAR_EXTENT));
    spot.position.x += 5.;
    assert!(!Cone::new(&spot).overlaps(center, CAR_EXTENT));
    spot.position = center - Vec3::Z * 25.;
    assert!(!Cone::new(&spot).overlaps(center, CAR_EXTENT));
}
