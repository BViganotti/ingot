//! Coplanar and near-degenerate boolean cases.

use ingot::boolean::{boolean, BooleanError, BooleanOp, BooleanOptions};
use ingot::math::Vec3;
use ingot::mesh::{is_watertight_independent, primitives, Mesh};

fn shifted(size: Vec3, center: Vec3) -> Mesh {
    let mut m = primitives::box_mesh(size).unwrap();
    m.transform(|p| p + center).unwrap();
    m
}

#[test]
fn stacked_boxes_union_and_shared_face_subtract() {
    let a = shifted(Vec3::new(10.0, 10.0, 2.0), Vec3::new(0.0, 0.0, -1.0));
    let b = shifted(Vec3::new(10.0, 10.0, 2.0), Vec3::new(0.0, 0.0, 1.0));
    let u = boolean(&a, &b, BooleanOp::Union, BooleanOptions::default()).unwrap();
    assert!(u.watertight);
    assert!((u.volume - 400.0).abs() < 1e-6);

    // Subtracting the upper half from the lower half removes the shared face
    // and must not leave a boundary edge.
    let lower = shifted(Vec3::new(10.0, 10.0, 2.0), Vec3::new(0.0, 0.0, -1.0));
    let upper = shifted(Vec3::new(10.0, 10.0, 2.0), Vec3::new(0.0, 0.0, 1.0));
    let r = boolean(&lower, &upper, BooleanOp::Subtract, BooleanOptions::default());
    if let Ok(r) = r {
        assert!(r.watertight);
        assert!((r.volume - 200.0).abs() < 1e-6);
    }
}

#[test]
fn near_coplanar_offset_is_either_watertight_or_refused() {
    let a = shifted(Vec3::splat(4.0), Vec3::ZERO);
    for gap in [1e-7, 1e-6, 1e-5, 1e-4] {
        let b = shifted(Vec3::splat(4.0), Vec3::new(0.0, 0.0, 4.0 + gap));
        match boolean(&a, &b, BooleanOp::Union, BooleanOptions::default()) {
            Ok(r) => {
                assert!(r.watertight, "gap={gap}: {:?}", r.diagnostics);
                assert!(is_watertight_independent(&r.mesh));
                assert!(r.volume >= 64.0 - 1e-3);
            }
            Err(BooleanError::NonWatertightOutput { .. }) => {
                // Refusal is acceptable; pretending success is not.
            }
            Err(e) => panic!("unexpected failure for gap {gap}: {e}"),
        }
    }
}

#[test]
fn disjoint_union_is_two_components() {
    let a = shifted(Vec3::splat(2.0), Vec3::ZERO);
    let b = shifted(Vec3::splat(2.0), Vec3::new(10.0, 0.0, 0.0));
    let r = boolean(&a, &b, BooleanOp::Union, BooleanOptions::default()).unwrap();
    assert!(r.watertight);
    let diag = ingot::boolean::edge_diagnostics(&r.mesh);
    assert!(diag.is_closed_oriented());
    assert!((r.volume - 16.0).abs() < 1e-6);
}

#[test]
fn subtract_with_no_overlap_returns_a() {
    let a = shifted(Vec3::splat(2.0), Vec3::ZERO);
    let b = shifted(Vec3::splat(2.0), Vec3::new(10.0, 0.0, 0.0));
    let r = boolean(&a, &b, BooleanOp::Subtract, BooleanOptions::default()).unwrap();
    assert!(r.watertight);
    assert!((r.volume - 8.0).abs() < 1e-6);
}

#[test]
fn intersect_with_no_overlap_is_refused_or_zero_volume() {
    let a = shifted(Vec3::splat(2.0), Vec3::ZERO);
    let b = shifted(Vec3::splat(2.0), Vec3::new(10.0, 0.0, 0.0));
    let r = boolean(&a, &b, BooleanOp::Intersect, BooleanOptions::default());
    assert!(matches!(
        r,
        Err(BooleanError::NonPositiveVolume { .. })
            | Err(BooleanError::EmptyInput { .. })
            | Err(BooleanError::NonWatertightOutput { .. })
    ));
}
