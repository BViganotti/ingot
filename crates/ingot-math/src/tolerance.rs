//! Explicit tolerances used across the kernel.
//!
//! Tolerances are never implicit magic numbers in geometric code. Every public
//! analysis entry point accepts a [`Tolerance`] (or uses [`Tolerance::default`])
//! and records it in the result.

use crate::vec::{Vec2, Vec3};

/// Linear and angular tolerances.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    /// Absolute linear distance in model units (millimetres by convention).
    pub linear: f64,
    /// Absolute angular tolerance in radians.
    pub angular: f64,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self {
            linear: 1.0e-6,
            angular: 1.0e-9,
        }
    }
}

impl Tolerance {
    pub const COARSE: Tolerance = Tolerance {
        linear: 1.0e-4,
        angular: 1.0e-6,
    };

    /// Construct and validate a tolerance. Zero and non-finite tolerances are
    /// rejected because they make every comparison ambiguous or impossible.
    pub fn new(linear: f64, angular: f64) -> Result<Self, &'static str> {
        if !linear.is_finite() || linear <= 0.0 {
            return Err("linear tolerance must be finite and positive");
        }
        if !angular.is_finite() || angular <= 0.0 {
            return Err("angular tolerance must be finite and positive");
        }
        Ok(Self { linear, angular })
    }

    #[inline]
    pub fn scalar_eq(self, a: f64, b: f64) -> bool {
        (a - b).abs() <= self.linear
    }

    #[inline]
    pub fn scalar_zero(self, a: f64) -> bool {
        a.abs() <= self.linear
    }

    #[inline]
    pub fn vec3_eq(self, a: Vec3, b: Vec3) -> bool {
        a.distance_sq(b) <= self.linear * self.linear
    }

    #[inline]
    pub fn vec2_eq(self, a: Vec2, b: Vec2) -> bool {
        a.distance_sq(b) <= self.linear * self.linear
    }

    /// Classify a value on a scale where `-1`, `0`, and `1` are meaningful.
    pub fn sign(self, value: f64) -> i8 {
        if value > self.linear {
            1
        } else if value < -self.linear {
            -1
        } else {
            0
        }
    }

    #[inline]
    pub fn angle_eq(self, a: f64, b: f64) -> bool {
        (a - b).abs() <= self.angular
    }

    /// True when a triangle is smaller than the linear tolerance in its
    /// shortest altitude, which is a practical degeneracy test.
    pub fn triangle_degenerate(self, a: Vec3, b: Vec3, c: Vec3) -> bool {
        let ab = b - a;
        let ac = c - a;
        let bc = c - b;
        let cross = ab.cross(ac);
        let longest = ab.length_sq().max(ac.length_sq()).max(bc.length_sq());
        if longest <= self.linear * self.linear {
            return true;
        }
        // Height to the longest edge: |cross| / longest.
        let longest_len = longest.sqrt();
        cross.length() / longest_len <= self.linear
    }
}

/// A three-dimensional bounding box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds3 {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds3 {
    pub fn empty() -> Self {
        Self {
            min: Vec3::splat(f64::INFINITY),
            max: Vec3::splat(f64::NEG_INFINITY),
        }
    }

    pub fn from_points(points: impl IntoIterator<Item = Vec3>) -> Self {
        let mut b = Self::empty();
        for p in points {
            b.expand_point(p);
        }
        b
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x || self.min.y > self.max.y || self.min.z > self.max.z
    }

    #[inline]
    pub fn expand_point(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }

    pub fn expand(&mut self, o: Self) {
        if !o.is_empty() {
            self.min = self.min.min(o.min);
            self.max = self.max.max(o.max);
        }
    }

    #[inline]
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    #[inline]
    pub fn size(&self) -> Vec3 {
        if self.is_empty() {
            Vec3::ZERO
        } else {
            self.max - self.min
        }
    }

    #[inline]
    pub fn diagonal(&self) -> f64 {
        self.size().length()
    }

    #[inline]
    pub fn contains(&self, p: Vec3, tol: f64) -> bool {
        p.x >= self.min.x - tol
            && p.y >= self.min.y - tol
            && p.z >= self.min.z - tol
            && p.x <= self.max.x + tol
            && p.y <= self.max.y + tol
            && p.z <= self.max.z + tol
    }

    #[inline]
    pub fn intersects(&self, o: &Self) -> bool {
        !self.is_empty()
            && !o.is_empty()
            && self.min.x <= o.max.x
            && self.max.x >= o.min.x
            && self.min.y <= o.max.y
            && self.max.y >= o.min.y
            && self.min.z <= o.max.z
            && self.max.z >= o.min.z
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid() {
        let t = Tolerance::default();
        assert!(Tolerance::new(t.linear, t.angular).is_ok());
        assert!(Tolerance::new(0.0, 1e-9).is_err());
        assert!(Tolerance::new(f64::NAN, 1e-9).is_err());
    }

    #[test]
    fn scalar_and_vector_equality() {
        let t = Tolerance::default();
        assert!(t.scalar_eq(1.0, 1.0 + 1e-8));
        assert!(!t.scalar_eq(1.0, 1.0 + 1e-3));
        assert!(t.vec3_eq(Vec3::ZERO, Vec3::new(1e-8, 0.0, 0.0)));
        assert!(!t.vec3_eq(Vec3::ZERO, Vec3::new(1e-3, 0.0, 0.0)));
    }

    #[test]
    fn degenerate_triangle_test() {
        let t = Tolerance::default();
        assert!(t.triangle_degenerate(Vec3::ZERO, Vec3::X, Vec3::new(2.0, 0.0, 0.0)));
        assert!(!t.triangle_degenerate(Vec3::ZERO, Vec3::X, Vec3::Y));
    }

    #[test]
    fn bounds_expand_and_contains() {
        let mut b = Bounds3::empty();
        assert!(b.is_empty());
        b.expand_point(Vec3::new(-1.0, 2.0, 0.0));
        b.expand_point(Vec3::new(3.0, -2.0, 5.0));
        assert_eq!(b.min, Vec3::new(-1.0, -2.0, 0.0));
        assert_eq!(b.max, Vec3::new(3.0, 2.0, 5.0));
        assert!(b.contains(Vec3::ZERO, 0.0));
        assert!(!b.contains(Vec3::splat(9.0), 0.0));
    }
}
