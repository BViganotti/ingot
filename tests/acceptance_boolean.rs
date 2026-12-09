//! Acceptance: watertight, volume-correct booleans on 1,000+ face meshes.

use ingot::boolean::{boolean, BooleanError, BooleanOp, BooleanOptions};
use ingot::math::Vec3;
use ingot::mesh::{is_watertight_independent, primitives, Mesh};

fn shifted_box(size: Vec3, center: Vec3) -> Mesh {
    let mut m = primitives::box_mesh(size).unwrap();
    m.transform(|p| p + center).unwrap();
    m
}

#[test]
fn thousand_face_boolean_is_watertight_with_small_volume_error() {
    let outer = primitives::cylinder(5.0, 20.0, 256).unwrap();
    let inner = primitives::cylinder(3.0, 30.0, 128).unwrap();
    assert!(outer.triangle_count() + inner.triangle_count() >= 1000);
    let r = boolean(
        &outer,
        &inner,
        BooleanOp::Subtract,
        BooleanOptions::default(),
    )
    .unwrap();
    assert!(r.watertight, "{:?}", r.diagnostics);
    assert!(is_watertight_independent(&r.mesh));
    let expected = std::f64::consts::PI * (25.0 - 9.0) * 20.0;
    let error = (r.volume - expected).abs() / expected;
    assert!(error < 1.0e-3, "volume error {error} (volume {})", r.volume);
}

#[test]
fn coplanar_union_and_intersection_are_exact() {
    let a = shifted_box(Vec3::new(4.0, 4.0, 4.0), Vec3::ZERO);
    let b = shifted_box(Vec3::new(4.0, 4.0, 4.0), Vec3::new(2.0, 0.0, 0.0));
    let union = boolean(&a, &b, BooleanOp::Union, BooleanOptions::default()).unwrap();
    assert!(union.watertight);
    assert!((union.volume - 96.0).abs() < 1e-6);
    let intersection = boolean(&a, &b, BooleanOp::Intersect, BooleanOptions::default()).unwrap();
    assert!(intersection.watertight);
    assert!((intersection.volume - 32.0).abs() < 1e-6);

    // Face-to-face stacked boxes exercise coplanar handling.
    let lower = shifted_box(Vec3::new(2.0, 2.0, 2.0), Vec3::new(0.0, 0.0, -1.0));
    let upper = shifted_box(Vec3::new(2.0, 2.0, 2.0), Vec3::new(0.0, 0.0, 1.0));
    let stacked = boolean(&lower, &upper, BooleanOp::Union, BooleanOptions::default()).unwrap();
    assert!(stacked.watertight);
    assert!((stacked.volume - 16.0).abs() < 1e-6);
}

#[test]
fn subtract_creates_a_closed_cavity() {
    let outer = shifted_box(Vec3::new(6.0, 6.0, 6.0), Vec3::ZERO);
    let inner = shifted_box(Vec3::new(2.0, 2.0, 2.0), Vec3::ZERO);
    let r = boolean(
        &outer,
        &inner,
        BooleanOp::Subtract,
        BooleanOptions::default(),
    )
    .unwrap();
    assert!(r.watertight);
    assert!((r.volume - 208.0).abs() < 1e-6);
    assert_eq!(r.diagnostics.boundary_edges, 0);
    assert_eq!(r.diagnostics.non_manifold_edges, 0);
}

#[test]
fn open_inputs_are_refused_with_typed_errors() {
    let mut open = Mesh::new();
    open.add_vertex(Vec3::ZERO).unwrap();
    open.add_vertex(Vec3::X).unwrap();
    open.add_vertex(Vec3::Y).unwrap();
    open.add_triangle(0, 1, 2).unwrap();
    let boxed = shifted_box(Vec3::splat(2.0), Vec3::ZERO);
    let err = boolean(&open, &boxed, BooleanOp::Union, BooleanOptions::default()).unwrap_err();
    assert!(matches!(err, BooleanError::NotWatertightInput { which: "a", .. }));
}
