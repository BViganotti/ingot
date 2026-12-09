//! Independent classification and diagnostics used to validate boolean output.

use ingot_math::Vec3;
use ingot_mesh::{Bvh, Mesh, Ray};
use std::collections::HashMap;

/// Edge incidence diagnostics computed without half-edge topology.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgeDiagnostics {
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    pub inconsistent_directed_edges: usize,
    pub edges: usize,
}

impl EdgeDiagnostics {
    pub fn is_closed_oriented(&self) -> bool {
        self.boundary_edges == 0
            && self.non_manifold_edges == 0
            && self.inconsistent_directed_edges == 0
    }
}

/// Compute edge diagnostics independently of the half-edge module.
pub fn edge_diagnostics(mesh: &Mesh) -> EdgeDiagnostics {
    let mut undirected: HashMap<(u32, u32), u32> = HashMap::new();
    let mut directed: HashMap<(u32, u32), u32> = HashMap::new();
    for t in mesh.triangles() {
        for k in 0..3 {
            let a = t[k];
            let b = t[(k + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            *undirected.entry(key).or_insert(0) += 1;
            *directed.entry((a, b)).or_insert(0) += 1;
        }
    }
    EdgeDiagnostics {
        boundary_edges: undirected.values().filter(|&&c| c == 1).count(),
        non_manifold_edges: undirected.values().filter(|&&c| c > 2).count(),
        inconsistent_directed_edges: directed.values().filter(|&&c| c > 1).sum::<u32>() as usize,
        edges: undirected.len(),
    }
}

/// Solid angle winding number of a point.
pub fn winding_number(mesh: &Mesh, p: Vec3) -> f64 {
    let mut total = 0.0;
    for i in 0..mesh.triangle_count() {
        let Some([a, b, c]) = mesh.triangle_points(i) else {
            continue;
        };
        total += triangle_solid_angle(p, a, b, c);
    }
    total / (4.0 * std::f64::consts::PI)
}

fn triangle_solid_angle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let va = a - p;
    let vb = b - p;
    let vc = c - p;
    let la = va.length();
    let lb = vb.length();
    let lc = vc.length();
    if la == 0.0 || lb == 0.0 || lc == 0.0 {
        return 0.0;
    }
    let num = va.dot(vb.cross(vc));
    let den = la * lb * lc + va.dot(vb) * lc + vb.dot(vc) * la + vc.dot(va) * lb;
    let a = 2.0 * num.atan2(den);
    if a.is_finite() {
        a
    } else {
        0.0
    }
}

/// Point-in-solid test using ray parity with a winding-number fallback.
pub fn point_inside(mesh: &Mesh, bvh: &Bvh, p: Vec3, eps: f64) -> bool {
    if !p.is_finite() {
        return false;
    }
    let dirs = [
        Vec3::new(0.577_350_269_189_625_8, 0.577_350_269_189_625_8, 0.577_350_269_189_625_8),
        Vec3::new(-0.267_261_241_246_693, 0.534_522_482_493_386, 0.801_783_723_740_079),
    ];
    let mut votes = 0;
    for d in dirs {
        let Some(ray) = Ray::new(p, d) else {
            continue;
        };
        let hits = bvh.raycast_all(mesh, ray);
        let mut count = 0;
        let mut last = f64::NEG_INFINITY;
        for hit in hits {
            if hit.t > eps && hit.t - last > eps * 4.0 {
                count += 1;
                last = hit.t;
            }
        }
        if count % 2 == 1 {
            votes += 1;
        }
    }
    if votes == 1 {
        winding_number(mesh, p) > 0.5
    } else {
        votes == 2
    }
}

/// Signed volume computed independently.
pub fn volume(mesh: &Mesh) -> f64 {
    let mut v = 0.0;
    for i in 0..mesh.triangle_count() {
        if let Some([a, b, c]) = mesh.triangle_points(i) {
            v += a.dot(b.cross(c)) / 6.0;
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_math::Tolerance;
    use ingot_mesh::primitives;

    #[test]
    fn diagnostics_for_closed_box() {
        let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
        let d = edge_diagnostics(&m);
        assert!(d.is_closed_oriented());
        assert_eq!(d.edges, 18);
        assert_eq!(d.boundary_edges, 0);
    }

    #[test]
    fn diagnostics_for_open_triangle() {
        let mut m = Mesh::new();
        m.add_vertex(Vec3::ZERO).unwrap();
        m.add_vertex(Vec3::X).unwrap();
        m.add_vertex(Vec3::Y).unwrap();
        m.add_triangle(0, 1, 2).unwrap();
        let d = edge_diagnostics(&m);
        assert_eq!(d.boundary_edges, 3);
        assert!(!d.is_closed_oriented());
    }

    #[test]
    fn inside_and_outside_box() {
        let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
        let bvh = Bvh::build(&m).unwrap();
        assert!(point_inside(&m, &bvh, Vec3::ZERO, Tolerance::default().linear));
        assert!(!point_inside(
            &m,
            &bvh,
            Vec3::new(4.0, 0.0, 0.0),
            Tolerance::default().linear
        ));
        assert!((winding_number(&m, Vec3::ZERO) - 1.0).abs() < 1e-12);
    }
}
