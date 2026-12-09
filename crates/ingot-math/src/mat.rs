//! Matrices, affine transforms, and orthonormal frames.

use crate::vec::{Vec2, Vec3};

/// A 3x3 matrix stored as three column vectors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3 {
    pub x: Vec3,
    pub y: Vec3,
    pub z: Vec3,
}

impl Default for Mat3 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mat3 {
    pub const IDENTITY: Mat3 = Mat3 {
        x: Vec3::new(1.0, 0.0, 0.0),
        y: Vec3::new(0.0, 1.0, 0.0),
        z: Vec3::new(0.0, 0.0, 1.0),
    };

    /// Build from rows (the more natural notation for hand-written matrices).
    #[inline]
    pub fn from_rows(r0: Vec3, r1: Vec3, r2: Vec3) -> Self {
        Self {
            x: Vec3::new(r0.x, r1.x, r2.x),
            y: Vec3::new(r0.y, r1.y, r2.y),
            z: Vec3::new(r0.z, r1.z, r2.z),
        }
    }

    #[inline]
    pub fn from_columns(x: Vec3, y: Vec3, z: Vec3) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub fn diagonal(a: f64, b: f64, c: f64) -> Self {
        Self {
            x: Vec3::new(a, 0.0, 0.0),
            y: Vec3::new(0.0, b, 0.0),
            z: Vec3::new(0.0, 0.0, c),
        }
    }

    pub fn rotation_x(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Self::from_rows(Vec3::X, Vec3::new(0.0, c, -s), Vec3::new(0.0, s, c))
    }

    pub fn rotation_y(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Self::from_rows(Vec3::new(c, 0.0, s), Vec3::Y, Vec3::new(-s, 0.0, c))
    }

    pub fn rotation_z(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Self::from_rows(Vec3::new(c, -s, 0.0), Vec3::new(s, c, 0.0), Vec3::Z)
    }

    /// Right-handed rotation of `angle` radians about a unit `axis`.
    pub fn axis_angle(axis: Vec3, angle: f64) -> Self {
        let a = axis.normalize_or_zero();
        let (s, c) = angle.sin_cos();
        let t = 1.0 - c;
        Self::from_rows(
            Vec3::new(t * a.x * a.x + c, t * a.x * a.y - s * a.z, t * a.x * a.z + s * a.y),
            Vec3::new(t * a.x * a.y + s * a.z, t * a.y * a.y + c, t * a.y * a.z - s * a.x),
            Vec3::new(t * a.x * a.z - s * a.y, t * a.y * a.z + s * a.x, t * a.z * a.z + c),
        )
    }

    #[inline]
    pub fn mul_vec(self, v: Vec3) -> Vec3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }

    pub fn mul(self, o: Self) -> Self {
        Self {
            x: self.mul_vec(o.x),
            y: self.mul_vec(o.y),
            z: self.mul_vec(o.z),
        }
    }

    #[inline]
    pub fn transpose(self) -> Self {
        Self::from_rows(
            Vec3::new(self.x.x, self.y.x, self.z.x),
            Vec3::new(self.x.y, self.y.y, self.z.y),
            Vec3::new(self.x.z, self.y.z, self.z.z),
        )
    }

    pub fn determinant(self) -> f64 {
        self.x.dot(self.y.cross(self.z))
    }

    pub fn inverse(self) -> Option<Self> {
        let det = self.determinant();
        if !det.is_finite() || det.abs() < 1.0e-300 {
            return None;
        }
        let inv = 1.0 / det;
        let c0 = self.y.cross(self.z) * inv;
        let c1 = self.z.cross(self.x) * inv;
        let c2 = self.x.cross(self.y) * inv;
        Some(Self::from_rows(c0, c1, c2))
    }

    /// Column-major array suitable for a WebGL `uniformMatrix3fv`.
    pub fn to_col_major(self) -> [f64; 9] {
        [
            self.x.x, self.x.y, self.x.z, self.y.x, self.y.y, self.y.z, self.z.x, self.z.y,
            self.z.z,
        ]
    }
}

/// A rigid or affine transform: `p -> linear * p + translation`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine3 {
    pub linear: Mat3,
    pub translation: Vec3,
}

impl Default for Affine3 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Affine3 {
    pub const IDENTITY: Affine3 = Affine3 {
        linear: Mat3::IDENTITY,
        translation: Vec3::ZERO,
    };

    pub fn new(linear: Mat3, translation: Vec3) -> Self {
        Self { linear, translation }
    }

    pub fn translation(t: Vec3) -> Self {
        Self {
            linear: Mat3::IDENTITY,
            translation: t,
        }
    }

    pub fn rotation(axis: Vec3, angle: f64) -> Self {
        Self::new(Mat3::axis_angle(axis, angle), Vec3::ZERO)
    }

    pub fn rotation_about(axis: Vec3, angle: f64, center: Vec3) -> Self {
        let r = Mat3::axis_angle(axis, angle);
        Self {
            linear: r,
            translation: center - r.mul_vec(center),
        }
    }

    pub fn scale(s: Vec3) -> Self {
        Self::new(Mat3::diagonal(s.x, s.y, s.z), Vec3::ZERO)
    }

    #[inline]
    pub fn transform_point(self, p: Vec3) -> Vec3 {
        self.linear.mul_vec(p) + self.translation
    }

    #[inline]
    pub fn transform_vector(self, v: Vec3) -> Vec3 {
        self.linear.mul_vec(v)
    }

    pub fn inverse(self) -> Option<Self> {
        let inv = self.linear.inverse()?;
        Some(Self {
            linear: inv,
            translation: -(inv.mul_vec(self.translation)),
        })
    }

    pub fn then(self, o: Self) -> Self {
        Self {
            linear: o.linear.mul(self.linear),
            translation: o.linear.mul_vec(self.translation) + o.translation,
        }
    }

    pub fn to_mat4(self) -> Mat4 {
        let mut m = [0.0; 16];
        for row in 0..3 {
            m[row * 4] = self.linear.x.component(row);
            m[row * 4 + 1] = self.linear.y.component(row);
            m[row * 4 + 2] = self.linear.z.component(row);
            m[row * 4 + 3] = self.translation.component(row);
        }
        m[15] = 1.0;
        Mat4 { m }
    }
}

/// A 4x4 matrix in row-major order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    pub m: [f64; 16],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4 {
        m: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    };

    pub fn from_cols_array(c: [f64; 16]) -> Self {
        let mut m = [0.0; 16];
        for row in 0..4 {
            for col in 0..4 {
                m[row * 4 + col] = c[col * 4 + row];
            }
        }
        Self { m }
    }

    pub fn to_col_major(self) -> [f64; 16] {
        let mut c = [0.0; 16];
        for row in 0..4 {
            for col in 0..4 {
                c[col * 4 + row] = self.m[row * 4 + col];
            }
        }
        c
    }

    pub fn perspective(fov_y: f64, aspect: f64, near: f64, far: f64) -> Self {
        let f = 1.0 / (fov_y * 0.5).tan();
        let mut m = [0.0; 16];
        m[0] = f / aspect;
        m[5] = f;
        m[10] = (far + near) / (near - far);
        m[11] = (2.0 * far * near) / (near - far);
        m[14] = -1.0;
        Self { m }
    }

    pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Self {
        let f = (target - eye).normalize_or_zero();
        let s = f.cross(up).normalize_or_zero();
        let u = s.cross(f);
        let mut m = [0.0; 16];
        m[0] = s.x;
        m[1] = s.y;
        m[2] = s.z;
        m[4] = u.x;
        m[5] = u.y;
        m[6] = u.z;
        m[8] = -f.x;
        m[9] = -f.y;
        m[10] = -f.z;
        m[12] = -s.dot(eye);
        m[13] = -u.dot(eye);
        m[14] = f.dot(eye);
        m[15] = 1.0;
        Self { m }
    }

    pub fn mul(self, o: Self) -> Self {
        let mut m = [0.0; 16];
        for row in 0..4 {
            for col in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += self.m[row * 4 + k] * o.m[k * 4 + col];
                }
                m[row * 4 + col] = sum;
            }
        }
        Self { m }
    }

    pub fn transform_point(self, p: Vec3) -> Vec3 {
        let x = self.m[0] * p.x + self.m[1] * p.y + self.m[2] * p.z + self.m[3];
        let y = self.m[4] * p.x + self.m[5] * p.y + self.m[6] * p.z + self.m[7];
        let z = self.m[8] * p.x + self.m[9] * p.y + self.m[10] * p.z + self.m[11];
        let w = self.m[12] * p.x + self.m[13] * p.y + self.m[14] * p.z + self.m[15];
        if w != 0.0 && w.is_finite() {
            Vec3::new(x / w, y / w, z / w)
        } else {
            Vec3::new(x, y, z)
        }
    }
}

/// An orthonormal frame with an origin, used by sketches and toolpaths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub origin: Vec3,
    pub x: Vec3,
    pub y: Vec3,
    pub z: Vec3,
}

impl Default for Frame {
    fn default() -> Self {
        Self::WORLD_XY
    }
}

impl Frame {
    pub const WORLD_XY: Frame = Frame {
        origin: Vec3::ZERO,
        x: Vec3::X,
        y: Vec3::Y,
        z: Vec3::Z,
    };

    /// Build a frame whose local z axis is `normal`.
    pub fn from_normal(origin: Vec3, normal: Vec3) -> Self {
        let z = normal.normalize_or_zero();
        if z.length_sq() == 0.0 {
            return Self::WORLD_XY;
        }
        let x = z.any_perpendicular();
        let y = z.cross(x);
        Self { origin, x, y, z }
    }

    #[inline]
    pub fn to_world(&self, p: Vec2) -> Vec3 {
        self.origin + self.x * p.x + self.y * p.y
    }

    #[inline]
    pub fn to_world3(&self, p: Vec3) -> Vec3 {
        self.origin + self.x * p.x + self.y * p.y + self.z * p.z
    }

    #[inline]
    pub fn to_local(&self, p: Vec3) -> Vec3 {
        let d = p - self.origin;
        Vec3::new(d.dot(self.x), d.dot(self.y), d.dot(self.z))
    }

    #[inline]
    pub fn direction_to_world(&self, d: Vec3) -> Vec3 {
        self.x * d.x + self.y * d.y + self.z * d.z
    }

    #[inline]
    pub fn direction_to_local(&self, d: Vec3) -> Vec3 {
        Vec3::new(d.dot(self.x), d.dot(self.y), d.dot(self.z))
    }

    pub fn affine(&self) -> Affine3 {
        Affine3::new(
            Mat3::from_columns(self.x, self.y, self.z),
            self.origin,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: Vec3, b: Vec3) {
        assert!((a - b).length() < 1e-12, "{a:?} != {b:?}");
    }

    #[test]
    fn rotation_axis_angle() {
        let r = Mat3::axis_angle(Vec3::Z, std::f64::consts::FRAC_PI_2);
        approx(r.mul_vec(Vec3::X), Vec3::Y);
        approx(r.mul_vec(Vec3::Y), -Vec3::X);
    }

    #[test]
    fn matrix_inverse_round_trip() {
        let m = Mat3::from_rows(
            Vec3::new(2.0, 1.0, 0.0),
            Vec3::new(1.0, 3.0, 1.0),
            Vec3::new(0.0, 1.0, 4.0),
        );
        let inv = m.inverse().unwrap();
        let p = Vec3::new(0.3, -1.2, 4.0);
        approx(inv.mul_vec(m.mul_vec(p)), p);
        assert!(m.mul(inv).determinant() > 0.99);
    }

    #[test]
    fn affine_inverse_and_composition() {
        let a = Affine3::rotation_about(Vec3::Z, 0.7, Vec3::new(1.0, 2.0, 3.0));
        let p = Vec3::new(4.0, -1.0, 2.0);
        approx(a.inverse().unwrap().transform_point(a.transform_point(p)), p);
        let b = Affine3::translation(Vec3::new(5.0, 0.0, 0.0));
        approx(a.then(b).transform_point(p), b.transform_point(a.transform_point(p)));
    }

    #[test]
    fn frame_round_trip() {
        let f = Frame::from_normal(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 1.0, -2.0));
        let p = Vec2::new(1.5, -0.25);
        let world = f.to_world(p);
        let local = f.to_local(world);
        approx(local, Vec3::new(p.x, p.y, 0.0));
    }

    #[test]
    fn perspective_and_look_at_are_finite() {
        let v = Mat4::look_at(Vec3::new(3.0, 3.0, 3.0), Vec3::ZERO, Vec3::Z);
        let p = Mat4::perspective(1.0, 1.5, 0.1, 100.0);
        let q = p.mul(v).transform_point(Vec3::ZERO);
        assert!(q.is_finite());
    }
}
