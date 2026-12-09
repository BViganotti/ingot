//! Sketch constraints, profiles, and feature construction.

use ingot::math::{Frame, Vec2, Vec3};
use ingot::model::{
    extrude, revolve, Constraint, Feature, FeatureOp, FeatureTree, Sketch, SketchError, ShapeKind,
};

#[test]
fn rectangle_dimensions_and_constraints() {
    let mut s = Sketch::rectangle(Frame::WORLD_XY, Vec2::new(2.0, 3.0), 10.0, 6.0).unwrap();
    let residual = s.solve().unwrap();
    assert!(residual < 1e-6);
    for c in &mut s.constraints {
        if let Constraint::Distance { a, b, value } = c {
            if *a == 1 && *b == 2 {
                *value = 9.0;
            }
        }
    }
    s.solve().unwrap();
    let loops = s.loops(48).unwrap();
    assert_eq!(loops.len(), 1);
    assert!((ingot::model::sketch::signed_area2(&loops[0]).abs() - 180.0).abs() < 1e-4);
}

#[test]
fn coincident_and_equal_length_constraints() {
    let mut s = Sketch::new(Frame::WORLD_XY);
    let a = s.add_point(Vec2::new(0.0, 0.0), true).unwrap();
    let b = s.add_point(Vec2::new(4.0, 0.0), false).unwrap();
    let c = s.add_point(Vec2::new(4.0, 3.0), false).unwrap();
    let d = s.add_point(Vec2::new(0.0, 3.0), false).unwrap();
    s.constraints.push(Constraint::Horizontal { a, b });
    s.constraints.push(Constraint::Vertical { a: b, b: c });
    s.constraints.push(Constraint::Horizontal { a: c, b: d });
    s.constraints.push(Constraint::Vertical { a: d, b: a });
    s.constraints
        .push(Constraint::EqualLength { a, b, c, d });
    s.solve().unwrap();
    let l0 = s.points[a].distance(s.points[b]);
    let l1 = s.points[c].distance(s.points[d]);
    assert!((l0 - l1).abs() < 1e-7);
}

#[test]
fn fixed_conflict_is_typed() {
    let mut s = Sketch::new(Frame::WORLD_XY);
    let a = s.add_point(Vec2::ZERO, true).unwrap();
    let b = s.add_point(Vec2::new(10.0, 0.0), true).unwrap();
    s.constraints.push(Constraint::Distance { a, b, value: 2.0 });
    assert!(matches!(s.solve(), Err(SketchError::Unsolved { .. })));
}

#[test]
fn circle_and_polygon_profiles() {
    let c = Sketch::circle(Frame::WORLD_XY, Vec2::ZERO, 3.0).unwrap();
    assert_eq!(c.loops(64).unwrap()[0].len(), 64);
    let p = Sketch::polygon(Frame::WORLD_XY, Vec2::ZERO, 5.0, 6).unwrap();
    let loops = p.loops(64).unwrap();
    assert_eq!(loops.len(), 1);
    assert_eq!(loops[0].len(), 6);
    assert!((ingot::model::sketch::signed_area2(&loops[0]).abs() - 3.0 * 25.0 * 3.0_f64.sqrt()).abs() < 1e-9);
}

#[test]
fn partial_revolve_and_tree_with_revolve() {
    let profile = Sketch::rectangle(Frame::WORLD_XY, Vec2::new(3.0, 0.0), 2.0, 6.0).unwrap();
    let m = revolve(&profile, 90.0, 32, 64).unwrap();
    assert!(ingot::mesh::is_watertight_independent(&m));
    let mut tree = FeatureTree::new();
    tree.push(Feature::new(
        "ring segment",
        FeatureOp::Base,
        ShapeKind::revolve(profile, 90.0, 32),
    ));
    let r = tree.rebuild().unwrap();
    assert!(r.mesh.volume() > 0.0);
    assert!(ingot::mesh::is_watertight_independent(&r.mesh));
}

#[test]
fn multiple_profiles_are_refused_by_extrude() {
    let mut s = Sketch::new(Frame::WORLD_XY);
    for (cx, cy) in [(0.0, 0.0), (10.0, 0.0)] {
        let base = s.points.len();
        s.add_point(Vec2::new(cx, cy), false).unwrap();
        s.add_point(Vec2::new(cx + 2.0, cy), false).unwrap();
        s.add_point(Vec2::new(cx + 1.0, cy + 2.0), false).unwrap();
        s.add_line(base, base + 1).unwrap();
        s.add_line(base + 1, base + 2).unwrap();
        s.add_line(base + 2, base).unwrap();
    }
    assert_eq!(s.loops(32).unwrap().len(), 2);
    assert!(extrude(&s, 2.0, 32).is_err());
    let _ = Vec3::ZERO;
}
