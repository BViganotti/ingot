//! Manifold, orientation, and watertightness validation.

use crate::halfedge::HalfEdgeMesh;
use crate::mesh::Mesh;
use std::collections::HashMap;

/// A full topology report. Values are counts unless noted otherwise.
#[derive(Clone, Debug, PartialEq)]
pub struct ManifoldReport {
    pub vertices: usize,
    pub edges: usize,
    pub faces: usize,
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    pub inconsistent_orientation: usize,
    pub connected_components: usize,
    pub euler_characteristic: i64,
    pub closed: bool,
    pub oriented: bool,
    pub signed_volume: f64,
    pub area: f64,
    pub tolerance: f64,
}

impl ManifoldReport {
    /// Watertight means closed, two-manifold, consistently outward oriented,
    /// and not a zero-volume sheet.
    pub fn is_watertight(&self) -> bool {
        self.closed
            && self.non_manifold_edges == 0
            && self.inconsistent_orientation == 0
            && self.signed_volume > 0.0
    }
}

/// Compute a manifold report from half-edge topology.
pub fn manifold_report(he: &HalfEdgeMesh, tolerance: f64) -> ManifoldReport {
    let boundary_edges = he.boundary_edge_count();
    let components = he.face_components().len();
    let mut signed_volume = 0.0;
    for fi in 0..he.faces.len() {
        let [a, b, c] = he.face_points(fi);
        signed_volume += a.dot(b.cross(c)) / 6.0;
    }
    let area = he.faces.iter().map(|f| f.area).sum();
    ManifoldReport {
        vertices: he.vertices.len(),
        edges: he.edge_count,
        faces: he.faces.len(),
        boundary_edges,
        non_manifold_edges: he.non_manifold_edges,
        inconsistent_orientation: he.duplicate_directed_edges,
        connected_components: components,
        euler_characteristic: he.vertices.len() as i64 - he.edge_count as i64
            + he.faces.len() as i64,
        closed: boundary_edges == 0 && he.non_manifold_edges == 0,
        oriented: he.duplicate_directed_edges == 0,
        signed_volume,
        area,
        tolerance,
    }
}

/// Convenience report directly from a mesh.
pub fn analyze(mesh: &Mesh) -> Result<ManifoldReport, crate::mesh::MeshError> {
    let he = HalfEdgeMesh::build(mesh)?;
    Ok(manifold_report(&he, 1.0e-9))
}

/// Count undirected edge incidences. Useful for independent validation.
pub fn edge_incidence(mesh: &Mesh) -> HashMap<(u32, u32), u32> {
    let mut map = HashMap::new();
    for t in mesh.triangles() {
        for k in 0..3 {
            let a = t[k];
            let b = t[(k + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            *map.entry(key).or_insert(0) += 1;
        }
    }
    map
}

/// Independent watertightness check using only undirected incidence and
/// signed volume, without the half-edge structure.
pub fn is_watertight_independent(mesh: &Mesh) -> bool {
    if mesh.is_empty() {
        return false;
    }
    let incidence = edge_incidence(mesh);
    if incidence.values().any(|&c| c != 2) {
        return false;
    }
    // Every directed edge must have exactly one opposite directed edge.
    let mut directed: HashMap<(u32, u32), u32> = HashMap::new();
    for t in mesh.triangles() {
        for k in 0..3 {
            *directed.entry((t[k], t[(k + 1) % 3])).or_insert(0) += 1;
        }
    }
    if directed.values().any(|&c| c != 1) {
        return false;
    }
    mesh.signed_volume() > 0.0
}

/// The signed volume computed independently from face centroids.
pub fn volume_by_tetrahedra(mesh: &Mesh) -> f64 {
    let mut v = 0.0;
    for i in 0..mesh.triangle_count() {
        if let Some([a, b, c]) = mesh.triangle_points(i) {
            v += a.dot(b.cross(c)) / 6.0;
        }
    }
    v
}

/// The area of all boundary loops as a set of polylines.
pub fn boundary_length(he: &HalfEdgeMesh) -> f64 {
    let mut total = 0.0;
    for loop_index in 0..he.boundary_loops.len() {
        let pts = he.boundary_loop_points(loop_index);
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            total += a.distance(b);
        }
    }
    total
}

/// Approximate surface normal consistency score in `[-1, 1]`: the area-weighted
/// mean of `normal . outward_reference`, where the reference is the vector from
/// the mesh centroid to the face centroid.
pub fn outward_consistency(mesh: &Mesh) -> f64 {
    let centroid = mesh.surface_centroid();
    let mut acc = 0.0;
    let mut area = 0.0;
    for i in 0..mesh.triangle_count() {
        let Some(n) = mesh.face_normal(i) else {
            continue;
        };
        let Some(c) = mesh.face_centroid(i) else {
            continue;
        };
        let dir = (c - centroid).normalize_or_zero();
        let a = mesh.face_area(i);
        acc += n.dot(dir) * a;
        area += a;
    }
    if area > 0.0 {
        acc / area
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives;
    use ingot_math::Vec3;

    #[test]
    fn box_is_watertight() {
        let m = primitives::box_mesh(Vec3::new(4.0, 5.0, 6.0)).unwrap();
        let r = analyze(&m).unwrap();
        assert_eq!(r.vertices, 8);
        assert_eq!(r.edges, 18);
        assert_eq!(r.faces, 12);
        assert_eq!(r.euler_characteristic, 2);
        assert_eq!(r.boundary_edges, 0);
        assert_eq!(r.non_manifold_edges, 0);
        assert_eq!(r.inconsistent_orientation, 0);
        assert!(r.is_watertight());
        assert!((r.signed_volume - 120.0).abs() < 1e-12);
        assert!(is_watertight_independent(&m));
        assert!((volume_by_tetrahedra(&m) - 120.0).abs() < 1e-12);
    }

    #[test]
    fn open_mesh_is_not_watertight() {
        let mut m = Mesh::new();
        m.add_vertex(Vec3::ZERO).unwrap();
        m.add_vertex(Vec3::X).unwrap();
        m.add_vertex(Vec3::Y).unwrap();
        m.add_triangle(0, 1, 2).unwrap();
        let r = analyze(&m).unwrap();
        assert_eq!(r.boundary_edges, 3);
        assert!(!r.is_watertight());
        assert!(!is_watertight_independent(&m));
        assert!(boundary_length(&HalfEdgeMesh::build(&m).unwrap()) > 3.0);
    }

    #[test]
    fn inconsistent_winding_is_detected() {
        let mut m = primitives::box_mesh(Vec3::new(1.0, 1.0, 1.0)).unwrap();
        // Flip a single triangle, creating two directed edges used twice.
        let t = m.triangles()[0];
        m.triangles_mut()[0] = [t[0], t[2], t[1]];
        let r = analyze(&m).unwrap();
        assert!(r.inconsistent_orientation > 0);
        assert!(!r.is_watertight());
        assert!(!is_watertight_independent(&m));
    }

    #[test]
    fn outward_consistency_of_box_is_one() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let score = outward_consistency(&m);
        assert!(score > 0.9, "score={score}");
    }
}
