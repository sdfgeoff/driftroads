//! Fixed cameras fitted to the three panels of concepts/06-fastback-tuner.png.
// Both axes use the same scale. Off-centre lenses keep the vehicle's origin
// aligned without stretching it to force agreement with a painted reference.
use super::*;
#[derive(Clone, Copy)]
pub struct Reference {
    pub size: (u32, u32),
    azimuth: f32,
    elevation: f32,
    distance: f32,
    pixels_per_metre: f32,
    origin: (f32, f32),
    pub lamps: bool,
}
impl Reference {
    pub fn shot(name: &str) -> Option<Self> {
        let (size, azimuth, elevation, distance, pixels_per_metre, origin) = match name {
            "--match-rear" => ((1774, 580), 38.87, 1.65, 18.14, 338.3, (969., 284.)),
            "--match-side" => ((973, 307), 88.54, 0.3, 24., 177.4, (491., 165.)),
            "--match-front" => ((801, 307), 154.06, 2.18, 11.76, 177., (382., 152.)),
            _ => return None,
        };
        Some(Self {
            size,
            azimuth,
            elevation,
            distance,
            pixels_per_metre,
            origin,
            lamps: name == "--match-front",
        })
    }
    pub(crate) fn wider(mut self) -> Self {
        self.pixels_per_metre *= 0.82;
        self
    }
    pub(super) fn camera(self, c: &Car) -> (Vec3, Vec3, Vec3, f32) {
        let (x, z) = self.azimuth.to_radians().sin_cos();
        let (y, h) = self.elevation.to_radians().sin_cos();
        let target = c.p + Vec3::Y * 0.83;
        let fov = 2. * (0.5 * self.size.1 as f32 / (self.distance * self.pixels_per_metre)).atan();
        (
            target + vec3(x * h, y, -z * h) * self.distance,
            target,
            Vec3::Y,
            fov,
        )
    }
    pub(super) fn shift(self, m: &mut Mat4) {
        m.z_axis.x = 1. - 2. * self.origin.0 / self.size.0 as f32;
        m.z_axis.y = 2. * self.origin.1 / self.size.1 as f32 - 1.;
    }
}
