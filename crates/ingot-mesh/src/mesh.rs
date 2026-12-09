//! Indexed triangle mesh with validation, welding, and basic measures.

use ingot_math::{Bounds3, Tolerance, Vec3};
use std::collections::HashMap;

/// A triangle indexes three positions.
pub type Tri = [u32; 3];

/// Hard limits applied by mesh construction and importers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshLimits {
    pub max_vertices: usize,
    pub max_triangles: usize,
    pub max_coordinate: f64,
}

impl Default for MeshLimits {
    fn default() -> Self {
        Self {
            max_vertices: 4_000_000,
            max_triangles: 8_000_000,
            max_coordinate: 1.0e9,
        }
    }
}

/// Typed mesh failures.
#[derive(Clone, Debug, PartialEq)]
pub enum MeshError {
    IndexOutOfBounds { index: u32, len: usize },
    NonFiniteCoordinate,
    CoordinateOutOfRange { value: f64, limit: f64 },
    TooManyVertices { limit: usize },
    TooManyTriangles { limit: usize },
    InvalidTolerance,
    EmptyMesh,
    NotClosed,
    NotOriented,
    NotManifold,
    DegenerateTriangle { index: usize },
}

impl std::fmt::Display for MeshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MeshError::IndexOutOfBounds { index, len } => {
                write!(f, "vertex index {index} out of bounds for {len} vertices")
            }
            MeshError::NonFiniteCoordinate => write!(f, "mesh contains a non-finite coordinate"),
            MeshError::CoordinateOutOfRange { value, limit } => {
                write!(f, "coordinate {value} exceeds limit {limit}")
            }
            MeshError::TooManyVertices { limit } => write!(f, "vertex limit {limit} exceeded"),
            MeshError::TooManyTriangles { limit } => write!(f, "triangle limit {limit} exceeded"),
            MeshError::InvalidTolerance => write!(f, "weld tolerance must be positive and finite"),
            MeshError::EmptyMesh => write!(f, "mesh is empty"),
            MeshError::NotClosed => write!(f, "mesh is not closed"),
            MeshError::NotOriented => write!(f, "mesh has inconsistent face orientation"),
            MeshError::NotManifold => write!(f, "mesh is not a two-manifold"),
            MeshError::DegenerateTriangle { index } => write!(f, "triangle {index} is degenerate"),
        }
    }
}

impl std::error::Error for MeshError {}

/// An indexed triangle mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    positions: Vec<Vec3>,
    triangles: Vec<Tri>,
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(vertices: usize, triangles: usize) -> Self {
        Self {
            positions: Vec::with_capacity(vertices),
            triangles: Vec::with_capacity(triangles),
        }
    }

    pub fn from_parts(positions: Vec<Vec3>, triangles: Vec<Tri>) -> Result<Self, MeshError> {
        let m = Self {
            positions,
            triangles,
        };
        m.validate(MeshLimits::default())?;
        Ok(m)
    }

    #[inline]
    pub fn positions(&self) -> &[Vec3] {
        &self.positions
    }

    #[inline]
    pub fn triangles(&self) -> &[Tri] {
        &self.triangles
    }

    #[inline]
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// Mutable triangle slice. Callers are responsible for keeping the mesh
    /// structurally valid; public analysis APIs revalidate on entry.
    #[inline]
    pub fn triangles_mut(&mut self) -> &mut [Tri] {
        &mut self.triangles
    }

    #[inline]
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    #[inline]
    pub fn position(&self, i: usize) -> Option<Vec3> {
        self.positions.get(i).copied()
    }

    #[inline]
    pub fn triangle(&self, i: usize) -> Option<Tri> {
        self.triangles.get(i).copied()
    }

    pub fn triangle_points(&self, i: usize) -> Option<[Vec3; 3]> {
        let t = *self.triangles.get(i)?;
        Some([
            *self.positions.get(t[0] as usize)?,
            *self.positions.get(t[1] as usize)?,
            *self.positions.get(t[2] as usize)?,
        ])
    }

    pub fn add_vertex(&mut self, p: Vec3) -> Result<u32, MeshError> {
        if !p.is_finite() {
            return Err(MeshError::NonFiniteCoordinate);
        }
        let limit = MeshLimits::default();
        if p.max_abs() > limit.max_coordinate {
            return Err(MeshError::CoordinateOutOfRange {
                value: p.max_abs(),
                limit: limit.max_coordinate,
            });
        }
        if self.positions.len() >= limit.max_vertices {
            return Err(MeshError::TooManyVertices {
                limit: limit.max_vertices,
            });
        }
        let i = self.positions.len() as u32;
        self.positions.push(p);
        Ok(i)
    }

    pub fn add_triangle(&mut self, a: u32, b: u32, c: u32) -> Result<usize, MeshError> {
        let n = self.positions.len();
        for &i in &[a, b, c] {
            if i as usize >= n {
                return Err(MeshError::IndexOutOfBounds {
                    index: i,
                    len: n,
                });
            }
        }
        if self.triangles.len() >= MeshLimits::default().max_triangles {
            return Err(MeshError::TooManyTriangles {
                limit: MeshLimits::default().max_triangles,
            });
        }
        self.triangles.push([a, b, c]);
        Ok(self.triangles.len() - 1)
    }

    /// Append another mesh, preserving vertex indices.
    pub fn append(&mut self, other: &Mesh) -> Result<(), MeshError> {
        let base = self.positions.len() as u32;
        if self.positions.len() + other.positions.len() > MeshLimits::default().max_vertices {
            return Err(MeshError::TooManyVertices {
                limit: MeshLimits::default().max_vertices,
            });
        }
        if self.triangles.len() + other.triangles.len() > MeshLimits::default().max_triangles {
            return Err(MeshError::TooManyTriangles {
                limit: MeshLimits::default().max_triangles,
            });
        }
        self.positions.extend_from_slice(&other.positions);
        for t in &other.triangles {
            self.triangles
                .push([t[0] + base, t[1] + base, t[2] + base]);
        }
        Ok(())
    }

    /// Validate indices, finiteness, and limits.
    pub fn validate(&self, limits: MeshLimits) -> Result<(), MeshError> {
        if self.positions.len() > limits.max_vertices {
            return Err(MeshError::TooManyVertices {
                limit: limits.max_vertices,
            });
        }
        if self.triangles.len() > limits.max_triangles {
            return Err(MeshError::TooManyTriangles {
                limit: limits.max_triangles,
            });
        }
        for p in &self.positions {
            if !p.is_finite() {
                return Err(MeshError::NonFiniteCoordinate);
            }
            if p.max_abs() > limits.max_coordinate {
                return Err(MeshError::CoordinateOutOfRange {
                    value: p.max_abs(),
                    limit: limits.max_coordinate,
                });
            }
        }
        for t in &self.triangles {
            for &i in t {
                if i as usize >= self.positions.len() {
                    return Err(MeshError::IndexOutOfBounds {
                        index: i,
                        len: self.positions.len(),
                    });
                }
            }
        }
        Ok(())
    }

    /// A mesh is structurally valid when every index resolves.
    pub fn indices_valid(&self) -> bool {
        self.triangles
            .iter()
            .all(|t| t.iter().all(|&i| (i as usize) < self.positions.len()))
    }

    pub fn bounds(&self) -> Bounds3 {
        Bounds3::from_points(self.positions.iter().copied())
    }

    pub fn face_normal(&self, i: usize) -> Option<Vec3> {
        let [a, b, c] = self.triangle_points(i)?;
        (b - a).cross(c - a).normalized()
    }

    pub fn face_normal_unnormalized(&self, i: usize) -> Option<Vec3> {
        let [a, b, c] = self.triangle_points(i)?;
        Some((b - a).cross(c - a))
    }

    pub fn face_area(&self, i: usize) -> f64 {
        self.face_normal_unnormalized(i)
            .map(|n| n.length() * 0.5)
            .unwrap_or(0.0)
    }

    pub fn area(&self) -> f64 {
        (0..self.triangles.len()).map(|i| self.face_area(i)).sum()
    }

    pub fn face_centroid(&self, i: usize) -> Option<Vec3> {
        let [a, b, c] = self.triangle_points(i)?;
        Some((a + b + c) / 3.0)
    }

    /// Signed volume via the divergence theorem. Positive for outward normals.
    pub fn signed_volume(&self) -> f64 {
        let mut v = 0.0;
        for t in &self.triangles {
            let a = self.positions[t[0] as usize];
            let b = self.positions[t[1] as usize];
            let c = self.positions[t[2] as usize];
            v += a.dot(b.cross(c));
        }
        v / 6.0
    }

    pub fn volume(&self) -> f64 {
        self.signed_volume().abs()
    }

    /// Area-weighted centroid of the surface.
    pub fn surface_centroid(&self) -> Vec3 {
        let mut total = 0.0;
        let mut acc = Vec3::ZERO;
        for i in 0..self.triangles.len() {
            let area = self.face_area(i);
            if let Some(c) = self.face_centroid(i) {
                acc = acc + c * area;
                total += area;
            }
        }
        if total > 0.0 {
            acc / total
        } else {
            Vec3::ZERO
        }
    }

    /// Area-weighted vertex normals.
    pub fn vertex_normals(&self) -> Vec<Vec3> {
        let mut normals = vec![Vec3::ZERO; self.positions.len()];
        for t in &self.triangles {
            let a = self.positions[t[0] as usize];
            let b = self.positions[t[1] as usize];
            let c = self.positions[t[2] as usize];
            let n = (b - a).cross(c - a);
            normals[t[0] as usize] = normals[t[0] as usize] + n;
            normals[t[1] as usize] = normals[t[1] as usize] + n;
            normals[t[2] as usize] = normals[t[2] as usize] + n;
        }
        for n in &mut normals {
            *n = n.normalize_or_zero();
        }
        normals
    }

    pub fn transform(&mut self, f: impl Fn(Vec3) -> Vec3) -> Result<(), MeshError> {
        for p in &mut self.positions {
            let q = f(*p);
            if !q.is_finite() {
                return Err(MeshError::NonFiniteCoordinate);
            }
            *p = q;
        }
        Ok(())
    }

    /// Flip every triangle's winding.
    pub fn flip(&mut self) {
        for t in &mut self.triangles {
            t.swap(1, 2);
        }
    }

    /// Ensure the closed mesh has positive signed volume. Returns `true` when
    /// the winding was flipped. This is useful immediately after import when
    /// the source convention is unknown.
    pub fn orient_outward(&mut self) -> bool {
        if self.signed_volume() < 0.0 {
            self.flip();
            true
        } else {
            false
        }
    }

    /// Remove vertices that no triangle references.
    pub fn compact(&mut self) -> usize {
        let mut remap = vec![u32::MAX; self.positions.len()];
        let mut kept = Vec::new();
        for t in &mut self.triangles {
            for i in t.iter_mut() {
                let old = *i as usize;
                if remap[old] == u32::MAX {
                    remap[old] = kept.len() as u32;
                    kept.push(self.positions[old]);
                }
                *i = remap[old];
            }
        }
        let removed = self.positions.len() - kept.len();
        self.positions = kept;
        removed
    }

    /// Weld vertices within `tolerance` using a deterministic spatial hash.
    ///
    /// The grid is aligned to the origin, so results are independent of hash
    /// iteration order.
    pub fn weld(&mut self, tolerance: f64) -> Result<WeldReport, MeshError> {
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(MeshError::InvalidTolerance);
        }
        let inv = 1.0 / tolerance;
        let mut grid: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
        let mut remap = vec![u32::MAX; self.positions.len()];
        let mut new_positions: Vec<Vec3> = Vec::with_capacity(self.positions.len());
        let mut merged = 0usize;
        let tol2 = tolerance * tolerance;

        for (i, &p) in self.positions.iter().enumerate() {
            let key = (
                (p.x * inv).floor() as i64,
                (p.y * inv).floor() as i64,
                (p.z * inv).floor() as i64,
            );
            let mut found = None;
            'search: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(bucket) = grid.get(&(key.0 + dx, key.1 + dy, key.2 + dz)) {
                            for &j in bucket {
                                if new_positions[j as usize].distance_sq(p) <= tol2 {
                                    found = Some(j);
                                    break 'search;
                                }
                            }
                        }
                    }
                }
            }
            match found {
                Some(j) => {
                    remap[i] = j;
                    merged += 1;
                }
                None => {
                    let j = new_positions.len() as u32;
                    new_positions.push(p);
                    remap[i] = j;
                    grid.entry(key).or_default().push(j);
                }
            }
        }

        let old_faces = self.triangles.len();
        let mut faces = Vec::with_capacity(old_faces);
        for t in &self.triangles {
            let a = remap[t[0] as usize];
            let b = remap[t[1] as usize];
            let c = remap[t[2] as usize];
            if a != b && b != c && a != c {
                faces.push([a, b, c]);
            }
        }
        let removed_faces = old_faces - faces.len();
        self.positions = new_positions;
        self.triangles = faces;
        Ok(WeldReport {
            input_vertices: remap.len(),
            output_vertices: self.positions.len(),
            merged_vertices: merged,
            removed_degenerate_faces: removed_faces,
        })
    }

    /// Remove triangles whose area is below `tolerance^2`.
    pub fn remove_degenerate(&mut self, tolerance: f64) -> usize {
        let limit = tolerance * tolerance;
        let old = self.triangles.len();
        self.triangles.retain(|t| {
            let a = self.positions[t[0] as usize];
            let b = self.positions[t[1] as usize];
            let c = self.positions[t[2] as usize];
            (b - a).cross(c - a).length_sq() > limit * 4.0
        });
        old - self.triangles.len()
    }

    /// Report the mesh as an indexed triangle soup with counts.
    pub fn summary(&self) -> MeshSummary {
        MeshSummary {
            vertices: self.positions.len(),
            triangles: self.triangles.len(),
            bounds: self.bounds(),
            signed_volume: self.signed_volume(),
            area: self.area(),
        }
    }

    /// Verify the closedness/orientation invariants at a given tolerance.
    pub fn check_closed(&self, tolerance: f64) -> Result<(), MeshError> {
        let he = crate::halfedge::HalfEdgeMesh::build(self)?;
        let report = crate::manifold::manifold_report(&he, tolerance);
        if report.boundary_edges > 0 || report.non_manifold_edges > 0 {
            return Err(MeshError::NotClosed);
        }
        if report.inconsistent_orientation > 0 {
            return Err(MeshError::NotOriented);
        }
        Ok(())
    }
}

/// Result of a weld operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeldReport {
    pub input_vertices: usize,
    pub output_vertices: usize,
    pub merged_vertices: usize,
    pub removed_degenerate_faces: usize,
}

/// Human-readable mesh statistics.
#[derive(Clone, Copy, Debug)]
pub struct MeshSummary {
    pub vertices: usize,
    pub triangles: usize,
    pub bounds: Bounds3,
    pub signed_volume: f64,
    pub area: f64,
}

/// Compare two meshes analytically: bounds, volume, area.
pub fn volume_error(a: &Mesh, b: &Mesh) -> f64 {
    let va = a.signed_volume();
    let vb = b.signed_volume();
    let denom = va.abs().max(vb.abs()).max(1.0e-12);
    (va - vb).abs() / denom
}

/// A simple tolerance-aware triangle degeneracy check.
pub fn triangle_is_degenerate(mesh: &Mesh, i: usize, tol: &Tolerance) -> bool {
    match mesh.triangle_points(i) {
        Some([a, b, c]) => tol.triangle_degenerate(a, b, c),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_tetra() -> Mesh {
        // Outward-oriented unit tetrahedron.
        let mut m = Mesh::new();
        let v = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ];
        for p in v {
            m.add_vertex(p).unwrap();
        }
        for t in [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]] {
            m.add_triangle(t[0], t[1], t[2]).unwrap();
        }
        m
    }

    #[test]
    fn volume_of_unit_tetrahedron() {
        let m = unit_tetra();
        assert!((m.signed_volume() - 1.0 / 6.0).abs() < 1e-12);
        assert!((m.area() - (3.0 + 1.732_050_807_568_877_2) / 2.0).abs() < 1e-12);
    }

    #[test]
    fn weld_merges_duplicate_positions() {
        let mut m = unit_tetra();
        // Duplicate every vertex by appending shifted triangles.
        let n = m.vertex_count() as u32;
        for i in 0..n {
            let p = m.position(i as usize).unwrap();
            m.add_vertex(p + Vec3::splat(1e-9)).unwrap();
        }
        let tris: Vec<Tri> = m.triangles().to_vec();
        for t in tris {
            m.add_triangle(t[0] + n, t[1] + n, t[2] + n).unwrap();
        }
        let report = m.weld(1e-6).unwrap();
        assert_eq!(report.output_vertices, 4);
        assert_eq!(m.triangle_count(), 8);
    }

    #[test]
    fn weld_rejects_bad_tolerance() {
        let mut m = unit_tetra();
        assert_eq!(m.weld(0.0), Err(MeshError::InvalidTolerance));
        assert_eq!(m.weld(f64::NAN), Err(MeshError::InvalidTolerance));
    }

    #[test]
    fn compact_removes_unused_vertices() {
        let mut m = unit_tetra();
        m.add_vertex(Vec3::splat(9.0)).unwrap();
        assert_eq!(m.compact(), 1);
        assert_eq!(m.vertex_count(), 4);
    }

    #[test]
    fn validate_rejects_out_of_range_indices() {
        let positions = vec![Vec3::ZERO, Vec3::X, Vec3::Y];
        let mesh = Mesh {
            positions,
            triangles: vec![[0, 1, 5]],
        };
        assert!(matches!(
            mesh.validate(MeshLimits::default()),
            Err(MeshError::IndexOutOfBounds { .. })
        ));
    }

    #[test]
    fn flip_reverses_volume() {
        let mut m = unit_tetra();
        let v = m.signed_volume();
        m.flip();
        assert!((m.signed_volume() + v).abs() < 1e-12);
    }
}
