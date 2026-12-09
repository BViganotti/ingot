//! Binary and ASCII STL import/export with explicit limits.
//!
//! The parser never trusts a triangle count, never allocates from an unchecked
//! length, and rejects non-finite coordinates.

use crate::mesh::{Mesh, MeshError};
use ingot_math::Vec3;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

/// Hard parser limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StlLimits {
    pub max_bytes: usize,
    pub max_triangles: usize,
    pub max_line_bytes: usize,
    pub max_coordinate: f64,
}

impl Default for StlLimits {
    fn default() -> Self {
        Self {
            max_bytes: 64 * 1024 * 1024,
            max_triangles: 1_500_000,
            max_line_bytes: 4096,
            max_coordinate: 1.0e9,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum StlError {
    Empty,
    TooLarge { bytes: usize, limit: usize },
    UnexpectedEof,
    TooManyTriangles { count: u64, limit: usize },
    NonFiniteCoordinate,
    CoordinateOutOfRange { value: f64, limit: f64 },
    InvalidAscii { line: usize, reason: &'static str },
    InvalidBinary,
    VertexCount { facet: usize, count: usize },
    Io(String),
    Mesh(MeshError),
}

impl std::fmt::Display for StlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StlError::Empty => write!(f, "STL input is empty"),
            StlError::TooLarge { bytes, limit } => {
                write!(f, "STL input has {bytes} bytes, limit is {limit}")
            }
            StlError::UnexpectedEof => write!(f, "STL input ended unexpectedly"),
            StlError::TooManyTriangles { count, limit } => {
                write!(f, "STL declares {count} triangles, limit is {limit}")
            }
            StlError::NonFiniteCoordinate => write!(f, "STL contains a non-finite coordinate"),
            StlError::CoordinateOutOfRange { value, limit } => {
                write!(f, "STL coordinate {value} exceeds limit {limit}")
            }
            StlError::InvalidAscii { line, reason } => {
                write!(f, "invalid ASCII STL at line {line}: {reason}")
            }
            StlError::InvalidBinary => write!(f, "invalid binary STL"),
            StlError::VertexCount { facet, count } => {
                write!(f, "facet {facet} has {count} vertices, expected 3")
            }
            StlError::Io(e) => write!(f, "STL I/O error: {e}"),
            StlError::Mesh(e) => write!(f, "STL mesh error: {e}"),
        }
    }
}

impl std::error::Error for StlError {}

impl From<MeshError> for StlError {
    fn from(e: MeshError) -> Self {
        StlError::Mesh(e)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StlFormat {
    Binary,
    Ascii,
}

/// Parse STL bytes, detecting binary versus ASCII safely.
pub fn parse(bytes: &[u8]) -> Result<(Mesh, StlFormat), StlError> {
    parse_with_limits(bytes, StlLimits::default())
}

pub fn parse_with_limits(bytes: &[u8], limits: StlLimits) -> Result<(Mesh, StlFormat), StlError> {
    if bytes.is_empty() {
        return Err(StlError::Empty);
    }
    if bytes.len() > limits.max_bytes {
        return Err(StlError::TooLarge {
            bytes: bytes.len(),
            limit: limits.max_bytes,
        });
    }
    // Binary detection: an exact 84 + 50*n layout. A file that merely starts
    // with "solid" can still be binary, and an ASCII file can begin otherwise.
    if bytes.len() >= 84 {
        let count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]);
        let expected = 84usize.saturating_add(50usize.saturating_mul(count as usize));
        if expected == bytes.len() {
            let mut mesh = parse_binary(bytes, &limits)?;
            mesh.weld(1.0e-9)?;
            mesh.remove_degenerate(1.0e-12);
            return Ok((mesh, StlFormat::Binary));
        }
    }
    let text = std::str::from_utf8(bytes).map_err(|_| StlError::InvalidBinary)?;
    let trimmed = text.trim_start();
    if trimmed.starts_with("solid") || trimmed.contains("facet") || trimmed.contains("vertex") {
        let mut mesh = parse_ascii(text, &limits)?;
        mesh.weld(1.0e-9)?;
        mesh.remove_degenerate(1.0e-12);
        return Ok((mesh, StlFormat::Ascii));
    }
    Err(StlError::InvalidBinary)
}

fn validate_coord(v: f64, limits: &StlLimits) -> Result<f64, StlError> {
    if !v.is_finite() {
        return Err(StlError::NonFiniteCoordinate);
    }
    if v.abs() > limits.max_coordinate {
        return Err(StlError::CoordinateOutOfRange {
            value: v,
            limit: limits.max_coordinate,
        });
    }
    Ok(v)
}

/// Parse an exact binary STL buffer.
pub fn parse_binary(bytes: &[u8], limits: &StlLimits) -> Result<Mesh, StlError> {
    if bytes.len() < 84 {
        return Err(StlError::UnexpectedEof);
    }
    let count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]);
    if count == 0 {
        return Err(StlError::Empty);
    }
    if count as usize > limits.max_triangles {
        return Err(StlError::TooManyTriangles {
            count: count as u64,
            limit: limits.max_triangles,
        });
    }
    let expected = 84usize
        .checked_add(50usize.saturating_mul(count as usize))
        .ok_or(StlError::InvalidBinary)?;
    if bytes.len() != expected {
        return Err(StlError::UnexpectedEof);
    }
    let mut mesh = Mesh::with_capacity(count as usize * 3, count as usize);
    let mut offset = 84usize;
    for _ in 0..count {
        // Skip the normal; it is recomputed from winding.
        offset += 12;
        let mut tri = [Vec3::ZERO; 3];
        for v in &mut tri {
            let mut c = [0.0f64; 3];
            for component in &mut c {
                let start = offset;
                let raw = [
                    bytes[start],
                    bytes[start + 1],
                    bytes[start + 2],
                    bytes[start + 3],
                ];
                *component = f32::from_le_bytes(raw) as f64;
                offset += 4;
            }
            *v = Vec3::new(
                validate_coord(c[0], limits)?,
                validate_coord(c[1], limits)?,
                validate_coord(c[2], limits)?,
            );
        }
        offset += 2; // attribute byte count
        let a = mesh.add_vertex(tri[0])?;
        let b = mesh.add_vertex(tri[1])?;
        let c = mesh.add_vertex(tri[2])?;
        mesh.add_triangle(a, b, c)?;
    }
    Ok(mesh)
}

/// Parse ASCII STL text.
pub fn parse_ascii(text: &str, limits: &StlLimits) -> Result<Mesh, StlError> {
    let mut mesh = Mesh::new();
    let mut vertices: Vec<Vec3> = Vec::with_capacity(3);
    let mut facets = 0usize;
    for (line_index, raw) in text.lines().enumerate() {
        let line_no = line_index + 1;
        if raw.len() > limits.max_line_bytes {
            return Err(StlError::InvalidAscii {
                line: line_no,
                reason: "line exceeds length limit",
            });
        }
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let keyword = parts.next().unwrap_or("");
        match keyword {
            "solid" | "endsolid" | "outer" | "endloop" | "endfacet" => {}
            "facet" => {
                facets += 1;
                if facets > limits.max_triangles {
                    return Err(StlError::TooManyTriangles {
                        count: facets as u64,
                        limit: limits.max_triangles,
                    });
                }
                vertices.clear();
            }
            "vertex" => {
                let x = parse_f64(parts.next(), line_no)?;
                let y = parse_f64(parts.next(), line_no)?;
                let z = parse_f64(parts.next(), line_no)?;
                if parts.next().is_some() {
                    return Err(StlError::InvalidAscii {
                        line: line_no,
                        reason: "trailing data after vertex",
                    });
                }
                vertices.push(Vec3::new(
                    validate_coord(x, limits)?,
                    validate_coord(y, limits)?,
                    validate_coord(z, limits)?,
                ));
                if vertices.len() > 3 {
                    return Err(StlError::VertexCount {
                        facet: facets,
                        count: vertices.len(),
                    });
                }
            }
            _ => {
                return Err(StlError::InvalidAscii {
                    line: line_no,
                    reason: "unrecognized keyword",
                })
            }
        }
        if line == "endfacet" {
            if vertices.len() != 3 {
                return Err(StlError::VertexCount {
                    facet: facets,
                    count: vertices.len(),
                });
            }
            let a = mesh.add_vertex(vertices[0])?;
            let b = mesh.add_vertex(vertices[1])?;
            let c = mesh.add_vertex(vertices[2])?;
            mesh.add_triangle(a, b, c)?;
        }
    }
    if facets == 0 || mesh.is_empty() {
        return Err(StlError::Empty);
    }
    Ok(mesh)
}

fn parse_f64(token: Option<&str>, line: usize) -> Result<f64, StlError> {
    let token = token.ok_or(StlError::InvalidAscii {
        line,
        reason: "missing coordinate",
    })?;
    token.parse::<f64>().map_err(|_| StlError::InvalidAscii {
        line,
        reason: "invalid coordinate",
    })
}

/// Read and parse an STL file with a bounded read.
pub fn read_file(path: impl AsRef<Path>) -> Result<(Mesh, StlFormat), StlError> {
    read_file_with_limits(path, StlLimits::default())
}

pub fn read_file_with_limits(
    path: impl AsRef<Path>,
    limits: StlLimits,
) -> Result<(Mesh, StlFormat), StlError> {
    let meta = std::fs::metadata(path.as_ref()).map_err(|e| StlError::Io(e.to_string()))?;
    if meta.len() > limits.max_bytes as u64 {
        return Err(StlError::TooLarge {
            bytes: meta.len() as usize,
            limit: limits.max_bytes,
        });
    }
    let mut file = File::open(path.as_ref()).map_err(|e| StlError::Io(e.to_string()))?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.read_to_end(&mut bytes)
        .map_err(|e| StlError::Io(e.to_string()))?;
    parse_with_limits(&bytes, limits)
}

/// Encode a mesh as binary STL.
pub fn to_binary_bytes(mesh: &Mesh) -> Result<Vec<u8>, StlError> {
    let count = u32::try_from(mesh.triangle_count()).map_err(|_| StlError::TooManyTriangles {
        count: mesh.triangle_count() as u64,
        limit: u32::MAX as usize,
    })?;
    let mut out = Vec::with_capacity(84 + 50 * mesh.triangle_count());
    let mut header = [0u8; 80];
    let name = b"Ingot binary STL";
    header[..name.len()].copy_from_slice(name);
    out.extend_from_slice(&header);
    out.extend_from_slice(&count.to_le_bytes());
    for i in 0..mesh.triangle_count() {
        let Some([a, b, c]) = mesh.triangle_points(i) else {
            continue;
        };
        let n = (b - a).cross(c - a).normalize_or_zero();
        for v in [n, a, b, c] {
            for component in [v.x, v.y, v.z] {
                if !component.is_finite() {
                    return Err(StlError::NonFiniteCoordinate);
                }
                out.extend_from_slice(&(component as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    Ok(out)
}

/// Write binary STL to a writer.
pub fn write_binary(mesh: &Mesh, mut writer: impl Write) -> Result<(), StlError> {
    let bytes = to_binary_bytes(mesh)?;
    writer
        .write_all(&bytes)
        .map_err(|e| StlError::Io(e.to_string()))
}

/// Encode a mesh as ASCII STL.
pub fn to_ascii_string(mesh: &Mesh) -> String {
    let mut s = String::with_capacity(mesh.triangle_count() * 120 + 32);
    s.push_str("solid ingot\n");
    for i in 0..mesh.triangle_count() {
        let Some([a, b, c]) = mesh.triangle_points(i) else {
            continue;
        };
        let n = (b - a).cross(c - a).normalize_or_zero();
        s.push_str(&format!("  facet normal {} {} {}\n", n.x, n.y, n.z));
        s.push_str("    outer loop\n");
        for v in [a, b, c] {
            s.push_str(&format!("      vertex {} {} {}\n", v.x, v.y, v.z));
        }
        s.push_str("    endloop\n  endfacet\n");
    }
    s.push_str("endsolid ingot\n");
    s
}

/// Write ASCII STL.
pub fn write_ascii(mesh: &Mesh, mut writer: impl Write) -> Result<(), StlError> {
    writer
        .write_all(to_ascii_string(mesh).as_bytes())
        .map_err(|e| StlError::Io(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifold::analyze;
    use crate::primitives;

    #[test]
    fn binary_round_trip() {
        let m = primitives::box_mesh(Vec3::new(2.0, 3.0, 4.0)).unwrap();
        let bytes = to_binary_bytes(&m).unwrap();
        let (back, format) = parse(&bytes).unwrap();
        assert_eq!(format, StlFormat::Binary);
        assert_eq!(back.triangle_count(), m.triangle_count());
        assert!((back.volume() - m.volume()).abs() < 1e-5);
        assert!(analyze(&back).unwrap().is_watertight());
    }

    #[test]
    fn ascii_round_trip() {
        let m = primitives::tetrahedron(2.0).unwrap();
        let text = to_ascii_string(&m);
        let (back, format) = parse(text.as_bytes()).unwrap();
        assert_eq!(format, StlFormat::Ascii);
        assert_eq!(back.triangle_count(), 4);
        assert!((back.volume() - m.volume()).abs() < 1e-9);
    }

    #[test]
    fn truncated_binary_fails() {
        let m = primitives::box_mesh(Vec3::splat(1.0)).unwrap();
        let mut bytes = to_binary_bytes(&m).unwrap();
        bytes.truncate(bytes.len() - 7);
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn huge_declared_count_fails_cleanly() {
        let mut bytes = vec![0u8; 84];
        bytes[80..84].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(
            parse(&bytes),
            Err(StlError::TooManyTriangles { .. })
                | Err(StlError::UnexpectedEof)
                | Err(StlError::InvalidBinary)
        ));
    }

    #[test]
    fn non_finite_ascii_fails() {
        let text = "solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 NaN 0\nendloop\nendfacet\nendsolid x\n";
        assert_eq!(
            parse(text.as_bytes()),
            Err(StlError::NonFiniteCoordinate)
        );
    }

    #[test]
    fn short_facet_fails() {
        let text = "solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nendloop\nendfacet\nendsolid x\n";
        assert!(parse(text.as_bytes()).is_err());
    }

    #[test]
    fn empty_input_fails() {
        assert_eq!(parse(b""), Err(StlError::Empty));
    }

    #[test]
    fn malformed_inputs_never_panic() {
        // Deterministic pseudo-random byte strings; every result is an error or
        // a valid mesh, never a panic.
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for len in 0..600 {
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
