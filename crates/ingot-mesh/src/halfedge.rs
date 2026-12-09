//! Half-edge topology built from an indexed triangle mesh.

use crate::mesh::{Mesh, MeshError};
use ingot_math::Vec3;
use std::collections::HashMap;

pub const NO_FACE: usize = usize::MAX;

#[derive(Clone, Debug)]
pub struct VertexData {
    pub position: Vec3,
    pub halfedge: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct HalfEdge {
    /// Vertex at the tail of this directed edge.
    pub origin: u32,
    pub twin: Option<usize>,
    pub next: usize,
    pub prev: usize,
    pub face: usize,
}

#[derive(Clone, Debug)]
pub struct FaceData {
    pub halfedge: usize,
    pub normal: Vec3,
    pub area: f64,
}

/// Half-edge topology plus derived adjacency.
#[derive(Clone, Debug)]
pub struct HalfEdgeMesh {
    pub vertices: Vec<VertexData>,
    pub halfedges: Vec<HalfEdge>,
    pub faces: Vec<FaceData>,
    pub boundary_loops: Vec<Vec<usize>>,
    /// Number of directed edges that appeared more than once. This includes
    /// opposite-facing duplicates and is a manifold failure.
    pub duplicate_directed_edges: usize,
    /// Number of undirected edges used by more than two faces.
    pub non_manifold_edges: usize,
    pub edge_count: usize,
}

impl HalfEdgeMesh {
    pub fn build(mesh: &Mesh) -> Result<Self, MeshError> {
        mesh.validate(crate::mesh::MeshLimits::default())?;
        if mesh.is_empty() {
            return Err(MeshError::EmptyMesh);
        }
        let nf = mesh.triangle_count();
        let nh = nf * 3;
        let mut vertices: Vec<VertexData> = mesh
            .positions()
            .iter()
            .map(|&position| VertexData {
                position,
                halfedge: None,
            })
            .collect();
        let mut halfedges = Vec::with_capacity(nh);
        let mut faces = Vec::with_capacity(nf);

        for (fi, t) in mesh.triangles().iter().enumerate() {
            let base = halfedges.len();
            for k in 0..3 {
                halfedges.push(HalfEdge {
                    origin: t[k],
                    twin: None,
                    next: base + (k + 1) % 3,
                    prev: base + (k + 2) % 3,
                    face: fi,
                });
                let v = t[k] as usize;
                if vertices[v].halfedge.is_none() {
                    vertices[v].halfedge = Some(base + k);
                }
            }
            let a = vertices[t[0] as usize].position;
            let b = vertices[t[1] as usize].position;
            let c = vertices[t[2] as usize].position;
            let cross = (b - a).cross(c - a);
            faces.push(FaceData {
                halfedge: base,
                normal: cross.normalize_or_zero(),
                area: cross.length() * 0.5,
            });
        }

        // Map every directed edge to the half-edges that use it.
        let mut directed: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for (hi, h) in halfedges.iter().enumerate() {
            let dest = halfedges[h.next].origin;
            directed.entry((h.origin, dest)).or_default().push(hi);
        }
        let mut duplicate_directed_edges = 0;
        for list in directed.values() {
            if list.len() > 1 {
                duplicate_directed_edges += list.len() - 1;
            }
        }
        for hi in 0..nh {
            let h = &halfedges[hi];
            let dest = halfedges[h.next].origin;
            if let Some(rev) = directed.get(&(dest, h.origin)) {
                if let Some(&twin) = rev.first() {
                    if twin != hi {
                        halfedges[hi].twin = Some(twin);
                    }
                }
            }
        }

        // Undirected incidence counts.
        let mut undirected: HashMap<(u32, u32), u32> = HashMap::new();
        for hi in 0..nh {
            let a = halfedges[hi].origin;
            let b = halfedges[halfedges[hi].next].origin;
            let key = if a < b { (a, b) } else { (b, a) };
            *undirected.entry(key).or_insert(0) += 1;
        }
        let non_manifold_edges = undirected.values().filter(|&&c| c > 2).count();

        let mut result = Self {
            vertices,
            halfedges,
            faces,
            boundary_loops: Vec::new(),
            duplicate_directed_edges,
            non_manifold_edges,
            edge_count: undirected.len(),
        };
        result.boundary_loops = result.find_boundary_loops();
        Ok(result)
    }

    fn find_boundary_loops(&self) -> Vec<Vec<usize>> {
        let n = self.halfedges.len();
        let mut visited = vec![false; n];
        let mut loops = Vec::new();
        for start in 0..n {
            if self.halfedges[start].twin.is_some() || visited[start] {
                continue;
            }
            let mut current = start;
            let mut boundary = Vec::new();
            let mut guard = 0usize;
            loop {
                if visited[current] {
                    break;
                }
                visited[current] = true;
                boundary.push(current);
                let mut next = self.halfedges[current].next;
                let mut inner_guard = 0usize;
                while let Some(twin) = self.halfedges[next].twin {
                    next = self.halfedges[twin].next;
                    inner_guard += 1;
                    if inner_guard > n {
                        break;
                    }
                }
                current = next;
                guard += 1;
                if current == start || guard > n {
                    break;
                }
            }
            if !boundary.is_empty() {
                loops.push(boundary);
            }
        }
        loops
    }

    #[inline]
    pub fn boundary_edge_count(&self) -> usize {
        self.halfedges.iter().filter(|h| h.twin.is_none()).count()
    }

    #[inline]
    pub fn is_closed(&self) -> bool {
        self.boundary_edge_count() == 0 && self.non_manifold_edges == 0
    }

    pub fn destination(&self, hi: usize) -> u32 {
        self.halfedges[self.halfedges[hi].next].origin
    }

    pub fn edge_vertices(&self, hi: usize) -> (Vec3, Vec3) {
        (
            self.vertices[self.halfedges[hi].origin as usize].position,
            self.vertices[self.destination(hi) as usize].position,
        )
    }

    pub fn face_vertices(&self, fi: usize) -> [u32; 3] {
        let h0 = self.faces[fi].halfedge;
        let h1 = self.halfedges[h0].next;
        let h2 = self.halfedges[h1].next;
        [
            self.halfedges[h0].origin,
            self.halfedges[h1].origin,
            self.halfedges[h2].origin,
        ]
    }

    pub fn face_points(&self, fi: usize) -> [Vec3; 3] {
        let v = self.face_vertices(fi);
        [
            self.vertices[v[0] as usize].position,
            self.vertices[v[1] as usize].position,
            self.vertices[v[2] as usize].position,
        ]
    }

    /// Faces adjacent across the three edges, with `None` at a boundary.
    pub fn face_neighbors(&self, fi: usize) -> [Option<usize>; 3] {
        let h0 = self.faces[fi].halfedge;
        let h1 = self.halfedges[h0].next;
        let h2 = self.halfedges[h1].next;
        [h0, h1, h2].map(|h| self.halfedges[h].twin.map(|t| self.halfedges[t].face))
    }

    /// Vertex indices of the one-ring, in traversal order.
    pub fn vertex_neighbors(&self, vi: usize) -> Vec<u32> {
        let mut out = Vec::new();
        let Some(start) = self.vertices[vi].halfedge else {
            return out;
        };
        let n = self.halfedges.len();
        let mut h = start;
        let mut guard = 0;
        // Walk backward to the first outgoing edge at a boundary.
        loop {
            let prev = self.halfedges[h].prev;
            let Some(twin) = self.halfedges[prev].twin else {
                break;
            };
            h = twin;
            guard += 1;
            if h == start || guard > n {
                break;
            }
        }
        guard = 0;
        loop {
            out.push(self.destination(h));
            let Some(twin) = self.halfedges[h].twin else {
                break;
            };
            h = self.halfedges[twin].next;
            guard += 1;
            if h == start || guard > n {
                break;
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Compute connected components of the dual graph (faces).
    pub fn face_components(&self) -> Vec<Vec<usize>> {
        let n = self.faces.len();
        let mut seen = vec![false; n];
        let mut components = Vec::new();
        for start in 0..n {
            if seen[start] {
                continue;
            }
            let mut stack = vec![start];
            seen[start] = true;
            let mut comp = Vec::new();
            while let Some(f) = stack.pop() {
                comp.push(f);
                for nb in self.face_neighbors(f).into_iter().flatten() {
                    if !seen[nb] {
                        seen[nb] = true;
                        stack.push(nb);
                    }
                }
            }
            comp.sort_unstable();
            components.push(comp);
        }
        components
    }

    /// Boundary loop as a sequence of positions.
    pub fn boundary_loop_points(&self, loop_index: usize) -> Vec<Vec3> {
        let Some(loop_) = self.boundary_loops.get(loop_index) else {
            return Vec::new();
        };
        loop_
            .iter()
            .map(|&h| self.vertices[self.halfedges[h].origin as usize].position)
            .collect()
    }

    /// Convert back to an indexed mesh.
    pub fn to_mesh(&self) -> Result<Mesh, MeshError> {
        let mut positions = Vec::with_capacity(self.vertices.len());
        for v in &self.vertices {
            positions.push(v.position);
        }
        let mut triangles = Vec::with_capacity(self.faces.len());
        for fi in 0..self.faces.len() {
            triangles.push(self.face_vertices(fi));
        }
        Mesh::from_parts(positions, triangles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives;

    #[test]
    fn tetrahedron_topology() {
        let m = primitives::tetrahedron(1.0).unwrap();
        let he = HalfEdgeMesh::build(&m).unwrap();
        assert_eq!(he.vertices.len(), 4);
        assert_eq!(he.faces.len(), 4);
        assert_eq!(he.halfedges.len(), 12);
        assert_eq!(he.boundary_edge_count(), 0);
        assert_eq!(he.edge_count, 6);
        assert_eq!(he.boundary_loops.len(), 0);
        assert_eq!(he.duplicate_directed_edges, 0);
        assert_eq!(he.non_manifold_edges, 0);
    }

    #[test]
    fn box_topology_and_neighbors() {
        let m = primitives::box_mesh(ingot_math::Vec3::new(2.0, 3.0, 4.0)).unwrap();
        let he = HalfEdgeMesh::build(&m).unwrap();
        assert_eq!(he.face_components().len(), 1);
        for f in 0..he.faces.len() {
            assert_eq!(he.face_neighbors(f).iter().flatten().count(), 3);
            assert!(he.faces[f].area > 0.0);
        }
        assert_eq!(he.edge_count, 18);
        assert_eq!(he.vertices.len(), 8);
        assert_eq!(he.faces.len(), 12);
        // Euler: V - E + F = 2.
        assert_eq!(
            he.vertices.len() as i64 - he.edge_count as i64 + he.faces.len() as i64,
            2
        );
    }

    #[test]
    fn open_triangle_has_boundary_loop() {
        let mut m = Mesh::new();
        m.add_vertex(Vec3::ZERO).unwrap();
        m.add_vertex(Vec3::X).unwrap();
        m.add_vertex(Vec3::Y).unwrap();
        m.add_triangle(0, 1, 2).unwrap();
        let he = HalfEdgeMesh::build(&m).unwrap();
        assert_eq!(he.boundary_edge_count(), 3);
        assert_eq!(he.boundary_loops.len(), 1);
        assert_eq!(he.boundary_loops[0].len(), 3);
        assert_eq!(he.face_components().len(), 1);
    }

    #[test]
    fn to_mesh_round_trip() {
        let m = primitives::box_mesh(ingot_math::Vec3::new(1.0, 2.0, 3.0)).unwrap();
        let he = HalfEdgeMesh::build(&m).unwrap();
        let back = he.to_mesh().unwrap();
        assert_eq!(back.triangle_count(), m.triangle_count());
        assert!((back.volume() - m.volume()).abs() < 1e-12);
    }
}
