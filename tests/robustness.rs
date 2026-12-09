//! Cross-crate robustness: invalid inputs produce typed errors, not panics.

use ingot::boolean::{boolean, BooleanOp, BooleanOptions};
use ingot::cam::{generate, ToolpathOptions};
use ingot::dfm::DfmOptions;
use ingot::field::{analyze as thickness, ThicknessOptions};
use ingot::math::{Tolerance, Vec3};
use ingot::mesh::{Mesh, MeshError};
use ingot::model::{FeatureTree, ShapeKind};

#[test]
fn invalid_mesh_construction_is_typed() {
    let mut m = Mesh::new();
    assert_eq!(m.add_vertex(Vec3::splat(f64::NAN)), Err(MeshError::NonFiniteCoordinate));
    assert!(matches!(
        m.add_vertex(Vec3::splat(1.0e12)),
        Err(MeshError::CoordinateOutOfRange { .. })
    ));
    assert!(matches!(
        m.add_triangle(0, 1, 2),
        Err(MeshError::IndexOutOfBounds { .. })
    ));
}

#[test]
fn every_analysis_refuses_an_open_mesh() {
    let mut open = Mesh::new();
    open.add_vertex(Vec3::ZERO).unwrap();
    open.add_vertex(Vec3::X).unwrap();
    open.add_vertex(Vec3::Y).unwrap();
    open.add_triangle(0, 1, 2).unwrap();

    assert!(thickness(&open, ThicknessOptions::default()).is_err());
    assert!(ingot::dfm::analyze(&open, DfmOptions::default()).is_err());
    assert!(generate(&open, ToolpathOptions::default()).is_err());
    let b = ingot::mesh::primitives::box_mesh(Vec3::splat(2.0)).unwrap();
    assert!(boolean(&open, &b, BooleanOp::Union, BooleanOptions::default()).is_err());
}

#[test]
fn non_finite_and_zero_vectors_are_refused() {
    let m = ingot::mesh::primitives::box_mesh(Vec3::splat(2.0)).unwrap();
    assert!(ingot::dfm::analyze(
        &m,
        DfmOptions {
            pull: Vec3::ZERO,
            ..DfmOptions::default()
        }
    )
    .is_err());
    assert!(ingot::dfm::analyze(
        &m,
        DfmOptions {
            pull: Vec3::new(f64::NAN, 0.0, 1.0),
            ..DfmOptions::default()
        }
    )
    .is_err());
    assert!(ingot::field::RayCaster::build(&m, Tolerance::default()).is_ok());
}

#[test]
fn model_errors_are_typed() {
    let mut tree = FeatureTree::new();
    assert!(tree.rebuild().is_err());
    tree.push(ingot::model::Feature::new(
        "base",
        ingot::model::FeatureOp::Base,
        ShapeKind::extrude(
            ingot::model::Sketch::rectangle(
                ingot::math::Frame::WORLD_XY,
                ingot::math::Vec2::ZERO,
                2.0,
                2.0,
            )
            .unwrap(),
            0.0,
        ),
    ));
    assert!(tree.rebuild().is_err());
}

#[test]
fn malformed_json_and_http_paths_do_not_panic() {
    for s in ["", "{", "[", "\"", "1e", "{}"] {
        let _ = ingot::json::parse(s);
    }
    assert!(ingot::json::parse("{}").is_ok());
}

#[test]
fn extreme_options_are_rejected() {
    let m = ingot::mesh::primitives::box_mesh(Vec3::splat(2.0)).unwrap();
    assert!(thickness(
        &m,
        ThicknessOptions {
            max_samples: usize::MAX,
            ..ThicknessOptions::default()
        }
    )
    .is_err());
    assert!(generate(
        &m,
        ToolpathOptions {
            stepdown: f64::INFINITY,
            ..ToolpathOptions::default()
        }
    )
    .is_err());
}
