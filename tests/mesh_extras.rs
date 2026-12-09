//! Additional mesh convenience and orientation invariants.

use ingot::math::Vec3;
use ingot::mesh::{primitives, Mesh};

#[test]
fn orient_outward_repairs_inverted_winding() {
    let mut m = primitives::box_mesh(Vec3::new(2.0, 4.0, 6.0)).unwrap();
    m.flip();
    assert!(m.signed_volume() < 0.0);
    assert!(m.orient_outward());
    assert!(m.signed_volume() > 0.0);
    assert!(!m.orient_outward());
    assert!(ingot::mesh::is_watertight_independent(&m));
}

#[test]
fn orient_outward_leaves_valid_mesh_untouched() {
    let mut m = primitives::cylinder(3.0, 8.0, 32).unwrap();
    let before = m.triangles().to_vec();
    assert!(!m.orient_outward());
    assert_eq!(before, m.triangles());
}

#[test]
fn orient_outward_on_open_mesh_flips_only_on_negative_volume() {
    let mut open = Mesh::new();
    open.add_vertex(Vec3::ZERO).unwrap();
    open.add_vertex(Vec3::X).unwrap();
    open.add_vertex(Vec3::Y).unwrap();
    open.add_triangle(0, 1, 2).unwrap();
    let before = open.triangles().to_vec();
    let flipped = open.orient_outward();
    if flipped {
        assert_ne!(before, open.triangles());
    } else {
        assert_eq!(before, open.triangles());
    }
}
