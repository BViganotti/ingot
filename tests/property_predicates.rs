//! Property tests for robust predicates.

use ingot::math::{orient2d, orient3d, try_orient2d, try_orient3d, PredicateError, Vec2, Vec3};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn i(&mut self, lo: i64, hi: i64) -> f64 {
        (lo + (self.next() % ((hi - lo + 1) as u64)) as i64) as f64
    }
}

#[test]
fn orient2d_matches_exact_integer_determinant() {
    let mut rng = Rng(0xdead_beef_1234_5678);
    for _ in 0..20_000 {
        let a = Vec2::new(rng.i(-50, 50), rng.i(-50, 50));
        let b = Vec2::new(rng.i(-50, 50), rng.i(-50, 50));
        let c = Vec2::new(rng.i(-50, 50), rng.i(-50, 50));
        let det = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        let expected = if det > 0.0 {
            1
        } else if det < 0.0 {
            -1
        } else {
            0
        };
        assert_eq!(orient2d(a, b, c), expected);
        assert_eq!(orient2d(a, c, b), -expected);
        // Translation invariance.
        let t = Vec2::new(rng.i(-10, 10), rng.i(-10, 10));
        assert_eq!(orient2d(a + t, b + t, c + t), expected);
    }
}

#[test]
fn orient3d_antisymmetry_and_coplanarity() {
    let mut rng = Rng(0x0bad_f00d_9876_5432);
    for _ in 0..10_000 {
        let a = Vec3::new(rng.i(-20, 20), rng.i(-20, 20), rng.i(-20, 20));
        let b = Vec3::new(rng.i(-20, 20), rng.i(-20, 20), rng.i(-20, 20));
        let c = Vec3::new(rng.i(-20, 20), rng.i(-20, 20), rng.i(-20, 20));
        let d = Vec3::new(rng.i(-20, 20), rng.i(-20, 20), rng.i(-20, 20));
        let s = orient3d(a, b, c, d);
        assert_eq!(orient3d(a, c, b, d), -s);
        assert_eq!(orient3d(b, a, c, d), -s);
        // A point on the plane through a, b, c has zero orientation.
        let u = b - a;
        let v = c - a;
        let n = u.cross(v);
        if n.length_sq() > 1.0e-9 {
            let p = a + u * 2.0 + v * 3.0;
            assert_eq!(orient3d(a, b, c, p), 0);
        }
    }
}

#[test]
fn near_degenerate_inputs_use_exact_fallback() {
    let a = Vec2::new(0.0, 0.0);
    let b = Vec2::new(1.0, 1.0);
    let c = Vec2::new(0.5 + 1.0e-16, 0.5);
    assert_eq!(orient2d(a, b, c), -1);
    let d = orient3d(
        Vec3::ZERO,
        Vec3::X,
        Vec3::Y,
        Vec3::new(0.2, 0.3, 1.0e-18),
    );
    assert_eq!(d, 1);
}

#[test]
fn non_finite_inputs_are_typed_errors() {
    assert_eq!(
        try_orient2d(Vec2::ZERO, Vec2::new(f64::NAN, 0.0), Vec2::Y),
        Err(PredicateError::NonFinite)
    );
    assert_eq!(
        try_orient3d(Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::splat(f64::INFINITY)),
        Err(PredicateError::NonFinite)
    );
    assert_eq!(orient3d(Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::splat(f64::NAN)), 0);
}
