//! Wavefront OBJ import/export with bounded parsing.
//!
//! Only geometry (`v` and `f`) is imported; texture and normal indices are
//! parsed and ignored. Polygons are triangulated with a fan. Indices are
//! validated as they are read, so a malformed file cannot cause out-of-bounds
//! access later.

use crate::mesh::{Mesh, MeshError};
use ingot_math::Vec3;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjLimits {
    pub max_bytes: usize,
    pub max_vertices: usize,
    pub max_faces: usize,
    pub max_line_bytes: usize,
    pub max_face_vertices: usize,
    pub max_coordinate: f64,
}

impl Default for ObjLimits {
    fn default() -> Self {
        Self {
            max_bytes: 128 * 1024 * 1024,
            max_vertices: 2_000_000,
            max_faces: 4_000_000,
            max_line_bytes: 16 * 1024,
            max_face_vertices: 4096,
            max_coordinate: 1.0e9,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ObjError {
    Empty,
    TooLarge { bytes: usize, limit: usize },
    TooManyVertices { limit: usize },
    TooManyFaces { limit: usize },
    LineTooLong { line: usize, limit: usize },
    InvalidUtf8,
    InvalidNumber { line: usize, field: &'static str },
    NonFiniteCoordinate { line: usize },
    CoordinateOutOfRange { line: usize, value: f64 },
    InvalidFace { line: usize, reason: &'static str },
    IndexOutOfRange { line: usize, index: i64, available: usize },
    FaceTooLong { line: usize, count: usize, limit: usize },
    Io(String),
    Mesh(MeshError),
}

impl std::fmt::Display for ObjError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ObjError::Empty => write!(f, "OBJ input is empty"),
            ObjError::TooLarge { bytes, limit } => {
                write!(f, "OBJ input has {bytes} bytes, limit is {limit}")
            }
            ObjError::TooManyVertices { limit } => write!(f, "OBJ vertex limit {limit} exceeded"),
            ObjError::TooManyFaces { limit } => write!(f, "OBJ face limit {limit} exceeded"),
            ObjError::LineTooLong { line, limit } => {
                write!(f, "OBJ line {line} exceeds {limit} bytes")
            }
            ObjError::InvalidUtf8 => write!(f, "OBJ input is not UTF-8"),
            ObjError::InvalidNumber { line, field } => {
                write!(f, "OBJ line {line} has an invalid {field}")
            }
            ObjError::NonFiniteCoordinate { line } => {
                write!(f, "OBJ line {line} has a non-finite coordinate")
            }
            ObjError::CoordinateOutOfRange { line, value } => {
                write!(f, "OBJ line {line} coordinate {value} out of range")
            }
            ObjError::InvalidFace { line, reason } => {
                write!(f, "OBJ line {line} has an invalid face: {reason}")
            }
            ObjError::IndexOutOfRange {
                line,
                index,
                available,
            } => write!(
                f,
                "OBJ line {line} references index {index}, only {available} vertices available"
            ),
            ObjError::FaceTooLong { line, count, limit } => {
                write!(f, "OBJ line {line} face has {count} vertices, limit is {limit}")
            }
            ObjError::Io(e) => write!(f, "OBJ I/O error: {e}"),
            ObjError::Mesh(e) => write!(f, "OBJ mesh error: {e}"),
        }
    }
}

impl std::error::Error for ObjError {}

impl From<MeshError> for ObjError {
    fn from(e: MeshError) -> Self {
        ObjError::Mesh(e)
    }
}

/// Parse OBJ bytes into a mesh.
pub fn parse(bytes: &[u8]) -> Result<Mesh, ObjError> {
    parse_with_limits(bytes, ObjLimits::default())
}

pub fn parse_with_limits(bytes: &[u8], limits: ObjLimits) -> Result<Mesh, ObjError> {
    if bytes.is_empty() {
        return Err(ObjError::Empty);
    }
    if bytes.len() > limits.max_bytes {
        return Err(ObjError::TooLarge {
            bytes: bytes.len(),
            limit: limits.max_bytes,
        });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| ObjError::InvalidUtf8)?;
    let mut positions: Vec<Vec3> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let mut poly: Vec<u32> = Vec::new();

    for (line_index, raw) in text.lines().enumerate() {
        let line_no = line_index + 1;
        if raw.len() > limits.max_line_bytes {
            return Err(ObjError::LineTooLong {
                line: line_no,
                limit: limits.max_line_bytes,
            });
        }
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split_whitespace();
        let keyword = fields.next().unwrap_or("");
        match keyword {
            "v" => {
                if positions.len() >= limits.max_vertices {
                    return Err(ObjError::TooManyVertices {
                        limit: limits.max_vertices,
                    });
                }
                let x = parse_num(fields.next(), line_no, "x")?;
                let y = parse_num(fields.next(), line_no, "y")?;
                let z = parse_num(fields.next(), line_no, "z")?;
                // Optional w component is accepted and ignored.
                let p = Vec3::new(x, y, z);
                if !p.is_finite() {
                    return Err(ObjError::NonFiniteCoordinate { line: line_no });
                }
                if p.max_abs() > limits.max_coordinate {
                    return Err(ObjError::CoordinateOutOfRange {
                        line: line_no,
                        value: p.max_abs(),
                    });
                }
                positions.push(p);
            }
            "f" => {
                if triangles.len() >= limits.max_faces {
                    return Err(ObjError::TooManyFaces {
                        limit: limits.max_faces,
                    });
                }
                poly.clear();
                for token in fields {
                    if poly.len() >= limits.max_face_vertices {
                        return Err(ObjError::FaceTooLong {
                            line: line_no,
                            count: poly.len() + 1,
                            limit: limits.max_face_vertices,
                        });
                    }
                    let vertex_token = token.split('/').next().unwrap_or("");
                    if vertex_token.is_empty() {
                        return Err(ObjError::InvalidFace {
                            line: line_no,
                            reason: "empty vertex index",
                        });
                    }
                    let index: i64 = vertex_token.parse().map_err(|_| ObjError::InvalidFace {
                        line: line_no,
                        reason: "vertex index is not an integer",
                    })?;
                    let resolved = if index > 0 {
                        index - 1
                    } else if index < 0 {
                        positions.len() as i64 + index
                    } else {
                        return Err(ObjError::InvalidFace {
                            line: line_no,
                            reason: "zero vertex index",
                        });
                    };
                    if resolved < 0 || resolved as usize >= positions.len() {
                        return Err(ObjError::IndexOutOfRange {
                            line: line_no,
                            index,
                            available: positions.len(),
                        });
                    }
                    poly.push(resolved as u32);
                }
                if poly.len() < 3 {
                    return Err(ObjError::InvalidFace {
                        line: line_no,
                        reason: "face has fewer than three vertices",
                    });
                }
                for k in 1..poly.len() - 1 {
                    if triangles.len() >= limits.max_faces {
                        return Err(ObjError::TooManyFaces {
                            limit: limits.max_faces,
                        });
                    }
                    triangles.push([poly[0], poly[k], poly[k + 1]]);
                }
            }
            _ => {
                // Unknown statements and unsupported attributes are ignored,
                // as required by the OBJ ecosystem convention.
            }
        }
    }
    if positions.is_empty() || triangles.is_empty() {
        return Err(ObjError::Empty);
    }
    let mut mesh = Mesh::from_parts(positions, triangles)?;
    mesh.weld(1.0e-9)?;
    mesh.remove_degenerate(1.0e-12);
    Ok(mesh)
}

fn parse_num(
    token: Option<&str>,
    line: usize,
    field: &'static str,
) -> Result<f64, ObjError> {
    let token = token.ok_or(ObjError::InvalidNumber { line, field })?;
    token
        .parse::<f64>()
        .map_err(|_| ObjError::InvalidNumber { line, field })
}

pub fn read_file(path: impl AsRef<Path>) -> Result<Mesh, ObjError> {
    read_file_with_limits(path, ObjLimits::default())
}

pub fn read_file_with_limits(path: impl AsRef<Path>, limits: ObjLimits) -> Result<Mesh, ObjError> {
    let meta = std::fs::metadata(path.as_ref()).map_err(|e| ObjError::Io(e.to_string()))?;
    if meta.len() > limits.max_bytes as u64 {
        return Err(ObjError::TooLarge {
            bytes: meta.len() as usize,
            limit: limits.max_bytes,
        });
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path.as_ref())
        .map_err(|e| ObjError::Io(e.to_string()))?
        .read_to_end(&mut bytes)
        .map_err(|e| ObjError::Io(e.to_string()))?;
    parse_with_limits(&bytes, limits)
}

pub fn to_obj_string(mesh: &Mesh) -> String {
    let mut s = String::with_capacity(mesh.vertex_count() * 40 + mesh.triangle_count() * 24);
    s.push_str("# Ingot OBJ export\n");
    s.push_str("# units: millimetres\n");
    for p in mesh.positions() {
        s.push_str(&format!("v {} {} {}\n", p.x, p.y, p.z));
    }
    for t in mesh.triangles() {
        s.push_str(&format!("f {} {} {}\n", t[0] + 1, t[1] + 1, t[2] + 1));
    }
    s
}

pub fn write_obj(mesh: &Mesh, mut writer: impl Write) -> Result<(), ObjError> {
    writer
        .write_all(to_obj_string(mesh).as_bytes())
        .map_err(|e| ObjError::Io(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifold::analyze;
    use crate::primitives;

    #[test]
    fn obj_round_trip() {
        let m = primitives::box_mesh(Vec3::new(2.0, 3.0, 4.0)).unwrap();
        let text = to_obj_string(&m);
        let back = parse(text.as_bytes()).unwrap();
        assert_eq!(back.triangle_count(), 12);
        assert_eq!(back.vertex_count(), 8);
        assert!((back.volume() - m.volume()).abs() < 1e-9);
        assert!(analyze(&back).unwrap().is_watertight());
    }

    #[test]
    fn polygons_are_fan_triangulated() {
        let text = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n";
        let m = parse(text.as_bytes()).unwrap();
        assert_eq!(m.triangle_count(), 2);
        assert!((m.area() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn negative_indices_resolve() {
        let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\n";
        let m = parse(text.as_bytes()).unwrap();
        assert_eq!(m.triangle_count(), 1);
    }

    #[test]
    fn slash_tokens_are_accepted() {
        let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvn 0 0 1\nf 1/1/1 2/1/1 3/1/1\n";
        let m = parse(text.as_bytes()).unwrap();
        assert_eq!(m.triangle_count(), 1);
    }

    #[test]
    fn out_of_range_and_zero_indices_fail() {
        let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 9\n";
        assert!(matches!(
            parse(text.as_bytes()),
            Err(ObjError::IndexOutOfRange { .. })
        ));
        let text0 = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 0 1 2\n";
        assert!(parse(text0.as_bytes()).is_err());
        let fwd = "f 1 2 3\nv 0 0 0\n";
        assert!(parse(fwd.as_bytes()).is_err());
    }

    #[test]
    fn invalid_numbers_and_nonfinite_fail() {
        assert!(parse(b"v 0 0\n").is_err());
        assert!(parse(b"v 0 0 nope\n").is_err());
        assert!(matches!(
            parse(b"v NaN 0 0\n"),
            Err(ObjError::NonFiniteCoordinate { .. })
        ));
    }

    #[test]
    fn limits_are_enforced() {
        let limits = ObjLimits {
            max_vertices: 2,
            ..ObjLimits::default()
        };
        assert!(matches!(
            parse_with_limits(b"v 0 0 0\nv 1 0 0\nv 0 1 0\n", limits),
            Err(ObjError::TooManyVertices { .. })
        ));
        let line_limits = ObjLimits {
            max_line_bytes: 4,
            ..ObjLimits::default()
        };
        assert!(matches!(
            parse_with_limits(b"v 0 0 0\n", line_limits),
            Err(ObjError::LineTooLong { .. })
        ));
    }

    #[test]
    fn empty_and_no_faces_fail() {
        assert_eq!(parse(b""), Err(ObjError::Empty));
        assert_eq!(parse(b"# only comments\n"), Err(ObjError::Empty));
        assert_eq!(parse(b"v 0 0 0\n"), Err(ObjError::Empty));
    }

    #[test]
    fn malformed_inputs_never_panic() {
        let mut state = 0x2545_f491_4f6c_dd1du64;
        for len in 0..500 {
            let mut bytes = Vec::with_capacity(len);
            for _ in 0..len {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push(state as u8);
            }
            let _ = parse(&bytes);
        }
    }
}
