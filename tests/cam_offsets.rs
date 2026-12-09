//! Polygon offset and cross-section contracts.

use ingot::cam::{offset_polygon, signed_area2, slice, Operation, ToolpathOptions};
use ingot::math::{Vec2, Vec3};
use ingot::mesh::primitives;

fn square(size: f64) -> Vec<Vec2> {
    vec![
        Vec2::new(0.0, 0.0),
        Vec2::new(size, 0.0),
        Vec2::new(size, size),
        Vec2::new(0.0, size),
    ]
}

#[test]
fn offset_moves_inward_and_outward() {
    let s = square(10.0);
    let inner = offset_polygon(&s, 2.0).unwrap();
    assert!((signed_area2(&inner) - 72.0).abs() < 1e-9);
    let outer = offset_polygon(&s, -2.0).unwrap();
    assert!((signed_area2(&outer) - 392.0).abs() < 1e-9);
    assert!(offset_polygon(&s, 6.0).is_none());
    assert!(offset_polygon(&s, -100.0).is_some());
}

#[test]
fn offset_handles_collinear_vertices_and_holes() {
    let mut s = square(10.0);
    // Subdivide the bottom edge.
    s.insert(1, Vec2::new(2.5, 0.0));
    s.insert(2, Vec2::new(5.0, 0.0));
    s.insert(3, Vec2::new(7.5, 0.0));
    let inner = offset_polygon(&s, 1.0).unwrap();
    assert!((signed_area2(&inner) - 128.0).abs() < 1e-9);

    let mut hole = square(6.0);
    hole.reverse(); // clockwise
    let grown = offset_polygon(&hole, -1.0).unwrap();
    assert!(signed_area2(&grown) < 0.0);
    assert!(signed_area2(&grown).abs() < signed_area2(&hole).abs());
}

#[test]
fn slice_box_and_pocket_orient_loops() {
    let boxm = primitives::box_mesh(Vec3::new(10.0, 6.0, 4.0)).unwrap();
    let loops = slice(&boxm, 0.0, 1e-6).unwrap();
    assert_eq!(loops.len(), 1);
    assert!((signed_area2(&loops[0]) - 120.0).abs() < 1e-6);

    let pocket = primitives::plate_with_rect_pocket(20.0, 20.0, 6.0, 8.0, 6.0, 2.0, 64).unwrap();
    let loops = slice(&pocket, 2.0, 1e-6).unwrap();
    assert_eq!(loops.len(), 2);
    let outer = loops.iter().find(|l| signed_area2(l) > 0.0).unwrap();
    let hole = loops.iter().find(|l| signed_area2(l) < 0.0).unwrap();
    assert!((signed_area2(outer) - 800.0).abs() < 1e-4);
    assert!((signed_area2(hole) + 96.0).abs() < 1e-4);
}

#[test]
fn slicing_outside_the_mesh_is_empty() {
    let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
    assert!(slice(&m, 10.0, 1e-6).unwrap().is_empty());
    assert!(slice(&m, -10.0, 1e-6).unwrap().is_empty());
}

#[test]
fn toolpath_operation_selection() {
    let pocket = primitives::plate_with_rect_pocket(20.0, 20.0, 6.0, 8.0, 6.0, 2.0, 64).unwrap();
    let pocket_path = ingot::cam::generate(
        &pocket,
        ToolpathOptions {
            operation: Operation::Pocket,
            tool_radius: 1.0,
            stepdown: 1.0,
            stepover: 1.0,
            ..ToolpathOptions::default()
        },
    )
    .unwrap();
    assert!(!pocket_path.segments.is_empty());
    assert!(pocket_path.levels.iter().all(|z| *z > -3.0));
}
