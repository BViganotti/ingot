//! Boolean refusal and diagnostics contracts.

use ingot::boolean::{boolean, BooleanError, BooleanOp, BooleanOptions};
use ingot::math::Vec3;
use ingot::mesh::{primitives, Mesh};

fn valid() -> Mesh {
    primitives::box_mesh(Vec3::splat(4.0)).unwrap()
}

#[test]
fn empty_inputs_are_named_and_refused() {
    let empty = Mesh::new();
    let err = boolean(&empty, &valid(), BooleanOp::Union, BooleanOptions::default()).unwrap_err();
    assert!(matches!(err, BooleanError::EmptyInput { which: "a" }));
    let err = boolean(&valid(), &empty, BooleanOp::Union, BooleanOptions::default()).unwrap_err();
    assert!(matches!(err, BooleanError::EmptyInput { which: "b" }));
}

#[test]
fn non_watertight_input_is_named_and_has_diagnostics() {
    let mut open = Mesh::new();
    open.add_vertex(Vec3::ZERO).unwrap();
    open.add_vertex(Vec3::X).unwrap();
    open.add_vertex(Vec3::Y).unwrap();
    open.add_triangle(0, 1, 2).unwrap();
    let err = boolean(&valid(), &open, BooleanOp::Subtract, BooleanOptions::default()).unwrap_err();
    match err {
        BooleanError::NotWatertightInput { which, diagnostics } => {
            assert_eq!(which, "b");
            assert_eq!(diagnostics.boundary_edges, 3);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn input_triangle_limit_is_enforced() {
    let a = primitives::sphere(2.0, 16, 24).unwrap();
    let b = valid();
    let options = BooleanOptions {
        max_input_triangles: 10,
        ..BooleanOptions::default()
    };
    let err = boolean(&a, &b, BooleanOp::Union, options).unwrap_err();
    assert!(matches!(err, BooleanError::TooManyInputTriangles { .. }));
}

#[test]
fn invalid_options_are_refused() {
    let a = valid();
    let b = valid();
    for options in [
        BooleanOptions {
            epsilon: 0.0,
            ..BooleanOptions::default()
        },
        BooleanOptions {
            epsilon: f64::NAN,
            ..BooleanOptions::default()
        },
        BooleanOptions {
            max_input_triangles: 0,
            ..BooleanOptions::default()
        },
    ] {
        assert!(matches!(
            boolean(&a, &b, BooleanOp::Union, options),
            Err(BooleanError::InvalidOptions { .. })
        ));
    }
}

#[test]
fn error_messages_are_actionable() {
    let err = BooleanError::NonPositiveVolume { volume: -1.0 };
    assert!(err.to_string().contains("-1"));
    let err = BooleanError::InvalidOptions {
        reason: "epsilon must be positive",
    };
    assert!(err.to_string().contains("epsilon"));
}
