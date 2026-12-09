//! Robust geometric orientation predicates.
//!
//! Each predicate first evaluates the determinant in `f64` and compares it to a
//! conservative forward error bound. When the sign is not certified, it falls
//! back to the exact dyadic arithmetic in [`crate::exact`]. The result is the
//! exact sign of the determinant of the given `f64` inputs.

use crate::exact;
use crate::vec::{Vec2, Vec3};

/// Failure modes for a predicate evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredicateError {
    /// One or more coordinates were NaN or infinite.
    NonFinite,
    /// The exponent spread was too large to scale exactly within the memory
    /// bound of the exact fallback.
    ExponentRange,
}

impl std::fmt::Display for PredicateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PredicateError::NonFinite => write!(f, "predicate input is not finite"),
            PredicateError::ExponentRange => write!(f, "predicate exponent range exceeds limit"),
        }
    }
}

impl std::error::Error for PredicateError {}

// Shewchuk's static error filters.
const ORIENT2D_ERRBOUND: f64 = 3.330_669_073_875_471_6e-16;
const ORIENT3D_ERRBOUND: f64 = 7.771_561_172_376_102_7e-16;

/// Exact-sign 2D orientation of `a`, `b`, `c`.
///
/// `1` means a counter-clockwise turn, `-1` clockwise, `0` collinear.
pub fn try_orient2d(a: Vec2, b: Vec2, c: Vec2) -> Result<i8, PredicateError> {
    if !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return Err(PredicateError::NonFinite);
    }
    let acx = a.x - c.x;
    let bcx = b.x - c.x;
    let acy = a.y - c.y;
    let bcy = b.y - c.y;
    let det = acx * bcy - acy * bcx;
    let detsum = (acx * bcy).abs() + (acy * bcx).abs();
    if det.abs() > ORIENT2D_ERRBOUND * detsum {
        return Ok(if det > 0.0 { 1 } else if det < 0.0 { -1 } else { 0 });
    }
    exact::orient2d_exact((a.x, a.y), (b.x, b.y), (c.x, c.y)).ok_or(PredicateError::ExponentRange)
}

/// Exact-sign 2D orientation, returning `0` when the input is not finite.
pub fn orient2d(a: Vec2, b: Vec2, c: Vec2) -> i8 {
    try_orient2d(a, b, c).unwrap_or(0)
}

/// Exact-sign 3D orientation of `d` relative to the plane through `a`, `b`, `c`.
///
/// Positive means `d` is on the side toward `cross(b - a, c - a)`.
pub fn try_orient3d(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> Result<i8, PredicateError> {
    if !a.is_finite() || !b.is_finite() || !c.is_finite() || !d.is_finite() {
        return Err(PredicateError::NonFinite);
    }
    let px = a.x - d.x;
    let py = a.y - d.y;
    let pz = a.z - d.z;
    let qx = b.x - d.x;
    let qy = b.y - d.y;
    let qz = b.z - d.z;
    let rx = c.x - d.x;
    let ry = c.y - d.y;
    let rz = c.z - d.z;

    let m0 = qy * rz - qz * ry;
    let m1 = qx * rz - qz * rx;
    let m2 = qx * ry - qy * rx;
    let det = px * m0 - py * m1 + pz * m2;

    let permanent = px.abs() * (qy * rz).abs()
        + px.abs() * (qz * ry).abs()
        + py.abs() * (qx * rz).abs()
        + py.abs() * (qz * rx).abs()
        + pz.abs() * (qx * ry).abs()
        + pz.abs() * (qy * rx).abs();
    if det.abs() > ORIENT3D_ERRBOUND * permanent {
        // The matrix determinant is the opposite of the dot-product side.
        return Ok(if det > 0.0 {
            -1
        } else if det < 0.0 {
            1
        } else {
            0
        });
    }
    exact::orient3d_exact(
        (a.x, a.y, a.z),
        (b.x, b.y, b.z),
        (c.x, c.y, c.z),
        (d.x, d.y, d.z),
    )
    .ok_or(PredicateError::ExponentRange)
}

/// Exact-sign 3D orientation, returning `0` for non-finite input.
pub fn orient3d(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> i8 {
    try_orient3d(a, b, c, d).unwrap_or(0)
}

/// Return the side of a plane (defined by point and normal) for `p`.
pub fn plane_side(point: Vec3, normal: Vec3, p: Vec3) -> i8 {
    let d = normal.dot(p - point);
    if d > 0.0 {
        1
    } else if d < 0.0 {
        -1
    } else {
        0
    }
}

/// Area-weighted triangle normal. The result is not normalized.
pub fn triangle_normal(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    (b - a).cross(c - a)
}

/// Twice the signed area of a 2D triangle.
pub fn triangle_area2(a: Vec2, b: Vec2, c: Vec2) -> f64 {
    (b - a).cross(c - a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v2(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }
    fn v3(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }

    #[test]
    fn simple_orientation() {
        assert_eq!(orient2d(v2(0.0, 0.0), v2(1.0, 0.0), v2(0.0, 1.0)), 1);
        assert_eq!(orient2d(v2(0.0, 0.0), v2(0.0, 1.0), v2(1.0, 0.0)), -1);
        assert_eq!(orient2d(v2(0.0, 0.0), v2(1.0, 1.0), v2(2.0, 2.0)), 0);
    }

    #[test]
    fn non_finite_is_rejected() {
        assert_eq!(
            try_orient2d(v2(0.0, 0.0), v2(f64::NAN, 0.0), v2(1.0, 1.0)),
            Err(PredicateError::NonFinite)
        );
        assert_eq!(orient2d(v2(0.0, 0.0), v2(f64::INFINITY, 0.0), v2(1.0, 1.0)), 0);
    }

    #[test]
    fn near_collinear_uses_exact_sign() {
        let a = v2(0.0, 0.0);
        let b = v2(1.0, 1.0);
        let c = v2(0.5 + 1.0e-16, 0.5);
        assert_eq!(orient2d(a, b, c), -1);
    }

    #[test]
    fn orientation_is_antisymmetric() {
        let a = v2(0.25, -3.5);
        let b = v2(7.0, 2.0);
        let c = v2(-1.0, 8.0);
        assert_eq!(orient2d(a, b, c), -orient2d(a, c, b));
        assert_eq!(orient2d(a, a, c), 0);
    }

    #[test]
    fn simple_3d_orientation() {
        let a = v3(0.0, 0.0, 0.0);
        let b = v3(1.0, 0.0, 0.0);
        let c = v3(0.0, 1.0, 0.0);
        assert_eq!(orient3d(a, b, c, v3(0.0, 0.0, 1.0)), 1);
        assert_eq!(orient3d(a, b, c, v3(0.0, 0.0, -1.0)), -1);
        assert_eq!(orient3d(a, b, c, v3(1.0, 1.0, 0.0)), 0);
    }

    #[test]
    fn exact_fallback_on_tiny_perturbation() {
        let a = v3(0.0, 0.0, 0.0);
        let b = v3(1.0, 0.0, 0.0);
        let c = v3(0.0, 1.0, 0.0);
        let d = v3(0.3, 0.3, 1.0e-18);
        assert_eq!(orient3d(a, b, c, d), 1);
        assert_eq!(orient3d(a, b, c, v3(0.3, 0.3, 0.0)), 0);
    }

    #[test]
    fn random_integer_points_match_naive_determinant() {
        // Deterministic pseudo-random grid; integer inputs keep the naive
        // determinant exact, providing an independent reference.
        let mut state = 0x1234_5678_9abc_def0u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % 21) as f64 - 10.0
        };
        for _ in 0..500 {
            let p = [v2(next(), next()), v2(next(), next()), v2(next(), next())];
            let naive = (p[1].x - p[0].x) * (p[2].y - p[0].y)
                - (p[1].y - p[0].y) * (p[2].x - p[0].x);
            let expected = if naive > 0.0 {
                1
            } else if naive < 0.0 {
                -1
            } else {
                0
            };
            assert_eq!(orient2d(p[0], p[1], p[2]), expected);
        }
    }
}
