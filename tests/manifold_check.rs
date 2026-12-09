//! Manifold validation and independent cross-checks.

use ingot::math::Vec3;
use ingot::mesh::{
    analyze, is_watertight_independent, manifold::boundary_length, manifold::outward_consistency,
    manifold::volume_by_tetrahedra, primitives, HalfEdgeMesh, Mesh,
};

#[test]
fn closed_primitives_agree_with_independent_checks() {
    let meshes = [
        primitives::box_mesh(Vec3::new(2.0, 4.0, 6.0)).unwrap(),
        primitives::cylinder(3.0, 8.0, 64).unwrap(),
        primitives::sphere(4.0, 24, 32).unwrap(),
        primitives::tube(5.0, 4.0, 10.0, 64).unwrap(),
        primitives::hollow_box(Vec3::new(10.0, 10.0, 10.0), 1.0).unwrap(),
    ];
    for m in &meshes {
        let r = analyze(m).unwrap();
        assert!(r.is_watertight(), "{r:?}");
        assert_eq!(r.boundary_edges, 0);
        assert_eq!(r.non_manifold_edges, 0);
        assert_eq!(r.inconsistent_orientation, 0);
        assert!(is_watertight_independent(m));
        assert!((volume_by_tetrahedra(m) - m.signed_volume()).abs() < 1e-9);
        assert!(r.signed_volume > 0.0);
    }
    assert!(outward_consistency(&meshes[0]) > 0.5);
}

#[test]
fn flipped_triangle_breaks_orientation_and_watertightness() {
    let mut m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
    let t = m.triangles()[0];
    m.triangles_mut()[0] = [t[0], t[2], t[1]];
    let r = analyze(&m).unwrap();
    assert!(r.inconsistent_orientation > 0);
    assert!(!r.is_watertight());
    assert!(!is_watertight_independent(&m));
}

#[test]
fn open_mesh_has_boundary_length_and_no_watertight_claim() {
    let mut m = Mesh::new();
    m.add_vertex(Vec3::ZERO).unwrap();
    m.add_vertex(Vec3::X).unwrap();
    m.add_vertex(Vec3::Y).unwrap();
    m.add_triangle(0, 1, 2).unwrap();
    let he = HalfEdgeMesh::build(&m).unwrap();
    let r = analyze(&m).unwrap();
    assert_eq!(r.boundary_edges, 3);
    assert!(!r.is_watertight());
    assert!(boundary_length(&he) > 3.0);
    assert!(!is_watertight_independent(&m));
}

#[test]
fn two_component_shell_is_still_watertight() {
    let m = primitives::hollow_box(Vec3::new(20.0, 20.0, 20.0), 2.0).unwrap();
    let r = analyze(&m).unwrap();
    assert_eq!(r.connected_components, 2);
    assert!(r.is_watertight());
    assert!((r.signed_volume - (8000.0 - 4096.0)).abs() < 1e-9);
}
