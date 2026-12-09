//! Explicit parser limit behavior.

use ingot::json::{parse_with_limits, JsonLimits};
use ingot::mesh::{obj, stl};

#[test]
fn stl_byte_triangle_and_line_limits() {
    let m = ingot::mesh::primitives::box_mesh(ingot::math::Vec3::splat(2.0)).unwrap();
    let bytes = stl::to_binary_bytes(&m).unwrap();
    let too_small = stl::StlLimits {
        max_bytes: 100,
        ..stl::StlLimits::default()
    };
    assert!(matches!(
        stl::parse_with_limits(&bytes, too_small),
        Err(stl::StlError::TooLarge { .. })
    ));
    let too_few = stl::StlLimits {
        max_triangles: 1,
        ..stl::StlLimits::default()
    };
    assert!(matches!(
        stl::parse_with_limits(&bytes, too_few),
        Err(stl::StlError::TooManyTriangles { .. })
    ));
    let ascii = "solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid x\n";
    let short_lines = stl::StlLimits {
        max_line_bytes: 8,
        ..stl::StlLimits::default()
    };
    assert!(matches!(
        stl::parse_with_limits(ascii.as_bytes(), short_lines),
        Err(stl::StlError::InvalidAscii { .. })
    ));
}

#[test]
fn obj_vertex_face_and_line_limits() {
    let text = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
    let vertex_limit = obj::ObjLimits {
        max_vertices: 2,
        ..obj::ObjLimits::default()
    };
    assert!(matches!(
        obj::parse_with_limits(text, vertex_limit),
        Err(obj::ObjError::TooManyVertices { .. })
    ));
    let face_limit = obj::ObjLimits {
        max_faces: 0,
        ..obj::ObjLimits::default()
    };
    assert!(matches!(
        obj::parse_with_limits(text, face_limit),
        Err(obj::ObjError::TooManyFaces { .. })
    ));
    let line_limit = obj::ObjLimits {
        max_line_bytes: 4,
        ..obj::ObjLimits::default()
    };
    assert!(matches!(
        obj::parse_with_limits(text, line_limit),
        Err(obj::ObjError::LineTooLong { .. })
    ));
    let face_len = obj::ObjLimits {
        max_face_vertices: 2,
        ..obj::ObjLimits::default()
    };
    let polygon = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
    assert!(matches!(
        obj::parse_with_limits(polygon, face_len),
        Err(obj::ObjError::FaceTooLong { .. })
    ));
}

#[test]
fn json_limits_are_independent() {
    let text = r#"{"a":[1,2,3],"b":"hello"}"#;
    assert!(parse_with_limits(
        text,
        JsonLimits {
            max_bytes: text.len() - 1,
            ..JsonLimits::default()
        }
    )
    .is_err());
    assert!(parse_with_limits(
        text,
        JsonLimits {
            max_nodes: 4,
            ..JsonLimits::default()
        }
    )
    .is_err());
    assert!(parse_with_limits(
        text,
        JsonLimits {
            max_depth: 1,
            ..JsonLimits::default()
        }
    )
    .is_err());
    assert!(parse_with_limits(
        text,
        JsonLimits {
            max_string: 3,
            ..JsonLimits::default()
        }
    )
    .is_err());
}

#[test]
fn limit_errors_are_displayable() {
    let e = stl::StlError::TooLarge {
        bytes: 10,
        limit: 5,
    };
    assert!(e.to_string().contains("10"));
    let e = obj::ObjError::IndexOutOfRange {
        line: 3,
        index: 9,
        available: 4,
    };
    assert!(e.to_string().contains("line 3"));
    let e = ingot::json::parse("[").unwrap_err();
    assert!(e.to_string().contains("JSON error"));
}
