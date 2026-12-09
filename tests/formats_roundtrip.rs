//! STL/OBJ format contracts and limits.

use ingot::mesh::{obj, primitives, stl, Mesh};

#[test]
fn binary_and_ascii_stl_round_trip() {
    let m = primitives::cylinder(3.0, 8.0, 64).unwrap();
    let binary = stl::to_binary_bytes(&m).unwrap();
    let (b, f) = stl::parse(&binary).unwrap();
    assert_eq!(f, stl::StlFormat::Binary);
    assert!((b.volume() / m.volume() - 1.0).abs() < 2e-6);
    let ascii = stl::to_ascii_string(&m);
    let (a, f) = stl::parse(ascii.as_bytes()).unwrap();
    assert_eq!(f, stl::StlFormat::Ascii);
    assert!((a.volume() / m.volume() - 1.0).abs() < 1e-6);
}

#[test]
fn obj_round_trip_and_polygon_fan() {
    let m = primitives::sphere(2.0, 16, 24).unwrap();
    let text = obj::to_obj_string(&m);
    let back = obj::parse(text.as_bytes()).unwrap();
    assert!((back.volume() - m.volume()).abs() < 1e-9);
    let quad = b"v 0 0 0\nv 2 0 0\nv 2 2 0\nv 0 2 0\nf 1 2 3 4\n";
    let q = obj::parse(quad).unwrap();
    assert_eq!(q.triangle_count(), 2);
    assert!((q.area() - 4.0).abs() < 1e-12);
}

#[test]
fn malformed_and_limited_inputs_are_rejected() {
    assert!(stl::parse(b"").is_err());
    assert!(obj::parse(b"").is_err());
    assert!(obj::parse(b"v 0 0 0\nf 1 2 3\n").is_err());
    assert!(obj::parse(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nv 1 1 0\nf 1 2 3 4\n").is_ok());
    let limits = obj::ObjLimits {
        max_vertices: 2,
        ..obj::ObjLimits::default()
    };
    assert!(obj::parse_with_limits(
        b"v 0 0 0\nv 1 0 0\nv 0 1 0\n",
        limits
    )
    .is_err());
    let stl_limits = stl::StlLimits {
        max_bytes: 16,
        ..stl::StlLimits::default()
    };
    assert!(stl::parse_with_limits(b"solid x\nendsolid x\n", stl_limits).is_err());
}

#[test]
fn non_finite_and_out_of_range_coordinates_are_rejected() {
    assert!(obj::parse(b"v NaN 0 0\n").is_err());
    assert!(stl::parse(b"solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 inf 0\nendloop\nendfacet\nendsolid x\n").is_err());
    let huge = format!("v 1e20 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n");
    assert!(obj::parse(huge.as_bytes()).is_err());
}

#[test]
fn empty_mesh_export_is_stable() {
    let m = Mesh::new();
    let binary = stl::to_binary_bytes(&m).unwrap();
    assert_eq!(binary.len(), 84);
    let ascii = stl::to_ascii_string(&m);
    assert!(ascii.starts_with("solid ingot"));
    let text = obj::to_obj_string(&m);
    assert!(text.starts_with("# Ingot"));
    assert_eq!(obj::parse(text.as_bytes()), Err(obj::ObjError::Empty));
}
