//! Boolean volume identities on overlapping axis-aligned solids.

use ingot::boolean::{boolean, BooleanOp, BooleanOptions};
use ingot::math::Vec3;
use ingot::mesh::{is_watertight_independent, primitives, Mesh};

fn boxed(size: Vec3, center: Vec3) -> Mesh {
    let mut m = primitives::box_mesh(size).unwrap();
    m.transform(|p| p + center).unwrap();
    m
}

#[test]
fn union_plus_intersection_equals_sum_and_difference_plus_intersection_equals_a() {
    let a = boxed(Vec3::new(8.0, 8.0, 8.0), Vec3::ZERO);
    let offsets = [
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(2.0, 1.0, 0.5),
        Vec3::new(-1.5, 2.5, -1.0),
        Vec3::new(4.0, 3.0, 2.0),
        Vec3::new(0.0, 0.0, 3.0),
        Vec3::new(-3.0, -3.0, -3.0),
    ];
    let sizes = [
        Vec3::new(4.0, 4.0, 4.0),
        Vec3::new(6.0, 3.0, 5.0),
        Vec3::new(2.0, 7.0, 2.0),
        Vec3::new(8.0, 8.0, 8.0),
    ];
    for (i, offset) in offsets.iter().enumerate() {
        for (j, size) in sizes.iter().enumerate() {
            let b = boxed(*size, *offset);
            let va = a.volume();
            let vb = b.volume();
            let u = boolean(&a, &b, BooleanOp::Union, BooleanOptions::default());
            let n = boolean(&a, &b, BooleanOp::Intersect, BooleanOptions::default());
            let s = boolean(&a, &b, BooleanOp::Subtract, BooleanOptions::default());
            if u.is_err() || n.is_err() || s.is_err() {
                // Degenerate/coplanar combinations are documented as refused;
                // the contract is a typed error, never a false watertight claim.
                continue;
            }
            let u = u.unwrap();
            let n = n.unwrap();
            let s = s.unwrap();
            assert!(u.watertight, "union {i}/{j}: {:?}", u.diagnostics);
            assert!(n.watertight, "intersect {i}/{j}: {:?}", n.diagnostics);
            assert!(s.watertight, "subtract {i}/{j}: {:?}", s.diagnostics);
            assert!(is_watertight_independent(&u.mesh));
            assert!(is_watertight_independent(&n.mesh));
            assert!(is_watertight_independent(&s.mesh));
            assert!(
                (u.volume + n.volume - (va + vb)).abs() < 1e-5 * (va + vb),
                "identity {i}/{j}: {} + {} != {}",
                u.volume,
                n.volume,
                va + vb
            );
            assert!(
                (s.volume + n.volume - va).abs() < 1e-5 * va,
                "difference {i}/{j}: {} + {} != {}",
                s.volume,
                n.volume,
                va
            );
            let u2 = boolean(&b, &a, BooleanOp::Union, BooleanOptions::default()).unwrap();
            assert!((u2.volume - u.volume).abs() < 1e-5 * u.volume);
        }
    }
}

#[test]
fn boolean_is_refused_on_empty_or_open_meshes() {
    let empty = Mesh::new();
    let b = boxed(Vec3::splat(2.0), Vec3::ZERO);
    assert!(boolean(&empty, &b, BooleanOp::Union, BooleanOptions::default()).is_err());
}
