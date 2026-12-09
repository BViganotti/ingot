//! Half-edge topology integration checks.

use ingot::math::Vec3;
use ingot::mesh::{primitives, HalfEdgeMesh, Mesh};

#[test]
fn box_topology_euler_and_adjacency() {
    let m = primitives::box_mesh(Vec3::new(2.0, 3.0, 4.0)).unwrap();
    let he = HalfEdgeMesh::build(&m).unwrap();
    assert_eq!(he.vertices.len(), 8);
    assert_eq!(he.faces.len(), 12);
    assert_eq!(he.halfedges.len(), 36);
    assert_eq!(he.edge_count, 18);
    assert_eq!(
        he.vertices.len() as i64 - he.edge_count as i64 + he.faces.len() as i64,
        2
    );
    assert!(he.is_closed());
    assert_eq!(he.boundary_loops.len(), 0);
    for f in 0..he.faces.len() {
        assert_eq!(he.face_neighbors(f).iter().flatten().count(), 3);
        assert!(he.faces[f].area > 0.0);
        assert!(he.faces[f].normal.is_finite());
    }
    for v in 0..he.vertices.len() {
        let n = he.vertex_neighbors(v);
        assert!((3..=6).contains(&n.len()), "vertex {v} degree {}", n.len());
    }
}

#[test]
fn open_mesh_boundary_loops_and_points() {
    let mut m = Mesh::new();
    m.add_vertex(Vec3::ZERO).unwrap();
    m.add_vertex(Vec3::X).unwrap();
    m.add_vertex(Vec3::Y).unwrap();
    m.add_triangle(0, 1, 2).unwrap();
    let he = HalfEdgeMesh::build(&m).unwrap();
    assert!(!he.is_closed());
    assert_eq!(he.boundary_edge_count(), 3);
    assert_eq!(he.boundary_loops.len(), 1);
    let pts = he.boundary_loop_points(0);
    assert_eq!(pts.len(), 3);
    assert!(pts.iter().all(|p| p.is_finite()));
}

#[test]
fn non_manifold_edge_is_detected() {
    // Three triangles share one edge, so the undirected edge has count 3.
    let mut m = Mesh::new();
    for p in [
        Vec3::ZERO,
        Vec3::X,
        Vec3::Y,
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 0.0, -1.0),
    ] {
        m.add_vertex(p).unwrap();
    }
    m.add_triangle(0, 1, 2).unwrap();
    m.add_triangle(0, 1, 3).unwrap();
    m.add_triangle(0, 1, 4).unwrap();
    let he = HalfEdgeMesh::build(&m).unwrap();
    assert!(he.non_manifold_edges > 0);
    assert!(!he.is_closed());
}

#[test]
fn topology_round_trip_preserves_geometry() {
    let m = primitives::tube(5.0, 4.0, 10.0, 32).unwrap();
    let he = HalfEdgeMesh::build(&m).unwrap();
    let back = he.to_mesh().unwrap();
    assert_eq!(back.triangle_count(), m.triangle_count());
    assert!((back.volume() - m.volume()).abs() < 1e-12);
    assert_eq!(he.face_components().len(), 1);
}
