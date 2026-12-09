//! Integration tests for the parametric model and CAM pipeline.

use ingot::cam::{
    check_interference, generate, to_gcode, GcodeOptions, InterferenceOptions, MoveKind, Operation,
    ToolpathOptions,
};
use ingot::math::{Frame, Vec2, Vec3};
use ingot::mesh::{primitives, Mesh};
use ingot::model::{extrude, revolve, Feature, FeatureOp, FeatureTree, ShapeKind, Sketch};

#[test]
fn parametric_plate_rebuilds_and_changes_with_parameters() {
    let mut tree = FeatureTree::plate_with_hole(Vec2::new(40.0, 30.0), 6.0, 4.0).unwrap();
    let a = tree.rebuild().unwrap();
    assert!(a.warnings.is_empty());
    assert!(ingot::mesh::is_watertight_independent(&a.mesh));
    let expected = 40.0 * 30.0 * 6.0 - std::f64::consts::PI * 16.0 * 6.0;
    assert!((a.mesh.volume() / expected - 1.0).abs() < 5e-3);
    if let ShapeKind::Extrude { sketch, .. } = &mut tree.features[1].shape {
        sketch.circles[0].radius = 6.0;
    }
    let b = tree.rebuild().unwrap();
    assert!(b.mesh.volume() < a.mesh.volume());
    assert_eq!(tree.features.len(), 2);
    assert_eq!(tree.features[1].op, FeatureOp::Subtract);
}

#[test]
fn extrude_and_revolve_match_analytic_volumes() {
    let s = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 12.0, 5.0).unwrap();
    let m = extrude(&s, 3.0, 64).unwrap();
    assert!((m.volume() - 180.0).abs() < 1e-9);

    let profile = Sketch::rectangle(Frame::WORLD_XY, Vec2::new(4.0, 0.0), 2.0, 10.0).unwrap();
    let r = revolve(&profile, 360.0, 128, 64).unwrap();
    let expected = std::f64::consts::PI * (25.0 - 9.0) * 10.0;
    assert!((r.volume() / expected - 1.0).abs() < 2e-3);
    assert!(ingot::mesh::is_watertight_independent(&r));
}

#[test]
fn feature_tree_union_and_intersection_are_watertight() {
    let base = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 20.0, 20.0).unwrap();
    let add = Sketch::rectangle(Frame::WORLD_XY, Vec2::new(12.0, 0.0), 10.0, 6.0).unwrap();
    let mut tree = FeatureTree::new();
    tree.push(Feature::new(
        "base",
        FeatureOp::Base,
        ShapeKind::extrude(base, 4.0),
    ));
    tree.push(Feature::new(
        "add",
        FeatureOp::Add,
        ShapeKind::extrude(add, 4.0),
    ));
    let r = tree.rebuild().unwrap();
    assert!(r.mesh.volume() > 1600.0);
    assert!(ingot::mesh::is_watertight_independent(&r.mesh));
}

#[test]
fn pocket_toolpath_is_clear_and_gcode_is_finite() {
    let m = primitives::plate_with_rect_pocket(30.0, 24.0, 8.0, 14.0, 10.0, 3.0, 96).unwrap();
    let path = generate(
        &m,
        ToolpathOptions {
            operation: Operation::Pocket,
            tool_radius: 1.5,
            stepdown: 1.0,
            stepover: 1.0,
            ..ToolpathOptions::default()
        },
    )
    .unwrap();
    assert!(!path.segments.is_empty());
    assert!(path.cutting_length > 0.0);
    assert!(path.segments.iter().any(|s| s.kind == MoveKind::Cut));
    let interference = check_interference(
        &path,
        &m,
        InterferenceOptions {
            tool_radius: 1.5,
            tolerance: 1e-4,
            sample_spacing: 0.5,
        },
    )
    .unwrap();
    assert!(interference.pass, "gouges={}", interference.gouges.len());
    let gcode = to_gcode(&path, GcodeOptions::default());
    assert!(gcode.contains("G21"));
    assert!(gcode.contains("M30"));
    assert!(!gcode.contains("NaN"));
}

#[test]
fn contour_toolpath_on_box_is_clear() {
    let m = primitives::box_mesh(Vec3::new(20.0, 12.0, 6.0)).unwrap();
    let path = generate(
        &m,
        ToolpathOptions {
            operation: Operation::Contour,
            tool_radius: 2.0,
            stepdown: 2.0,
            stepover: 2.0,
            ..ToolpathOptions::default()
        },
    )
    .unwrap();
    let r = check_interference(
        &path,
        &m,
        InterferenceOptions {
            tool_radius: 2.0,
            tolerance: 1e-3,
            sample_spacing: 0.5,
        },
    )
    .unwrap();
    assert!(r.pass, "gouges={}", r.gouges.len());
    assert!(path.levels.iter().all(|z| *z <= 3.0 && *z >= -3.0));
}

#[test]
fn model_and_cam_refuse_invalid_input() {
    let mut tree = FeatureTree::new();
    tree.push(Feature::new(
        "sub",
        FeatureOp::Subtract,
        ShapeKind::extrude(
            Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 4.0, 4.0).unwrap(),
            2.0,
        ),
    ));
    assert!(tree.rebuild().is_err());

    let mut open = Mesh::new();
    open.add_vertex(Vec3::ZERO).unwrap();
    open.add_vertex(Vec3::X).unwrap();
    open.add_vertex(Vec3::Y).unwrap();
    open.add_triangle(0, 1, 2).unwrap();
    assert!(generate(&open, ToolpathOptions::default()).is_err());
}

