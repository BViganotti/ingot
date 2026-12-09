//! Welding determinism, tolerances, and degenerate cleanup.

use ingot::math::Vec3;
use ingot::mesh::{primitives, Mesh, MeshError};

#[test]
fn weld_merges_near_duplicates_and_is_idempotent() {
    let mut m = primitives::tetrahedron(2.0).unwrap();
    let n = m.vertex_count() as u32;
    let original: Vec<Vec3> = m.positions().to_vec();
    for p in &original {
        m.add_vertex(*p + Vec3::splat(1e-8)).unwrap();
    }
    for t in m.triangles().to_vec() {
        m.add_triangle(t[0] + n, t[1] + n, t[2] + n).unwrap();
    }
    let r = m.weld(1e-6).unwrap();
    assert_eq!(r.output_vertices, original.len());
    assert_eq!(r.merged_vertices, original.len());
    let again = m.weld(1e-6).unwrap();
    assert_eq!(again.merged_vertices, 0);
    assert_eq!(again.output_vertices, r.output_vertices);
}

#[test]
fn weld_rejects_invalid_tolerances() {
    let mut m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
    for t in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(m.weld(t), Err(MeshError::InvalidTolerance));
    }
}

#[test]
fn weld_removes_collapsed_faces() {
    let mut m = Mesh::new();
    let a = m.add_vertex(Vec3::ZERO).unwrap();
    let b = m.add_vertex(Vec3::new(1e-12, 0.0, 0.0)).unwrap();
    let c = m.add_vertex(Vec3::Y).unwrap();
    m.add_triangle(a, b, c).unwrap();
    let r = m.weld(1e-6).unwrap();
    assert_eq!(r.output_vertices, 2);
    assert_eq!(m.triangle_count(), 0);
}

#[test]
fn degenerate_removal_is_tolerance_aware() {
    let mut m = Mesh::new();
    m.add_vertex(Vec3::ZERO).unwrap();
    m.add_vertex(Vec3::X).unwrap();
    m.add_vertex(Vec3::new(2.0, 0.0, 0.0)).unwrap();
    m.add_triangle(0, 1, 2).unwrap();
    assert_eq!(m.remove_degenerate(1e-9), 1);
    assert_eq!(m.triangle_count(), 0);
}

#[test]
fn compact_preserves_referenced_geometry() {
    let mut m = primitives::box_mesh(Vec3::new(2.0, 3.0, 4.0)).unwrap();
    let volume = m.volume();
    for _ in 0..5 {
        m.add_vertex(Vec3::splat(100.0)).unwrap();
    }
    assert_eq!(m.compact(), 5);
    assert_eq!(m.vertex_count(), 8);
    assert!((m.volume() - volume).abs() < 1e-12);
}
