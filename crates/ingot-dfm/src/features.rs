//! Deterministic, rule-based manufacturing feature recognition.
//!
//! The recognizer works on the half-edge mesh, groups adjacent faces with
//! similar normals into patches, fits planes and cylinders, and then applies
//! explicit geometric rules. There is no learning, no training data, and no
//! external oracle.

use crate::DfmError;
use ingot_math::Vec3;
use ingot_mesh::{HalfEdgeMesh, Mesh};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FeatureKind {
    Hole,
    Pocket,
    Boss,
    Rib,
    Slot,
}

impl FeatureKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FeatureKind::Hole => "hole",
            FeatureKind::Pocket => "pocket",
            FeatureKind::Boss => "boss",
            FeatureKind::Rib => "rib",
            FeatureKind::Slot => "slot",
        }
    }

    pub fn all() -> [FeatureKind; 5] {
        [
            FeatureKind::Hole,
            FeatureKind::Pocket,
            FeatureKind::Boss,
            FeatureKind::Rib,
            FeatureKind::Slot,
        ]
    }
}

#[derive(Clone, Debug)]
pub struct Feature {
    pub kind: FeatureKind,
    pub faces: Vec<u32>,
    pub position: Vec3,
    pub axis: Vec3,
    pub diameter: f64,
    pub depth: f64,
    pub height: f64,
    pub length: f64,
    pub width: f64,
    pub area: f64,
    pub confidence: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeatureOptions {
    pub pull: Vec3,
    /// Faces whose normals differ by more than this are not grouped.
    pub normal_group_deg: f64,
    /// A patch is planar when all normals agree within this angle.
    pub planar_deg: f64,
    pub min_diameter: f64,
    pub min_depth: f64,
    pub min_area: f64,
    pub min_height: f64,
}

impl Default for FeatureOptions {
    fn default() -> Self {
        Self {
            pull: Vec3::Z,
            normal_group_deg: 20.0,
            planar_deg: 10.0,
            min_diameter: 0.5,
            min_depth: 0.5,
            min_area: 0.5,
            min_height: 0.2,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FeatureReport {
    pub features: Vec<Feature>,
    pub patch_count: usize,
    pub planar_patches: usize,
    pub cylindrical_patches: usize,
    pub method: &'static str,
}

#[derive(Clone, Debug)]
struct Patch {
    faces: Vec<usize>,
    vertices: Vec<u32>,
    area: f64,
    normal: Vec3,
    centroid: Vec3,
    bounds_min: Vec3,
    bounds_max: Vec3,
    min_pull: f64,
    max_pull: f64,
    planar: bool,
}

#[derive(Clone, Debug)]
struct CylinderFit {
    axis: Vec3,
    center: Vec3,
    radius: f64,
    rms: f64,
    concave: bool,
}

/// Recognize features on a closed mesh.
pub fn recognize(
    mesh: &Mesh,
    options: FeatureOptions,
) -> Result<FeatureReport, DfmError> {
    if mesh.is_empty() {
        return Err(DfmError::EmptyMesh);
    }
    let pull = options.pull.normalized().ok_or(DfmError::InvalidPull)?;
    if !options.normal_group_deg.is_finite()
        || options.normal_group_deg <= 0.0
        || options.normal_group_deg > 90.0
    {
        return Err(DfmError::InvalidOptions {
            reason: "normal_group_deg must be in (0, 90]",
        });
    }
    let he = HalfEdgeMesh::build(mesh).map_err(|_| DfmError::EmptyMesh)?;
    let nf = he.faces.len();
    let normals: Vec<Vec3> = he.faces.iter().map(|f| f.normal).collect();
    let group_cos = options.normal_group_deg.to_radians().cos();
    let planar_cos = options.planar_deg.to_radians().cos();

    // Group adjacent faces with similar normals.
    let mut visited = vec![false; nf];
    let mut patches: Vec<Patch> = Vec::new();
    for start in 0..nf {
        if visited[start] {
            continue;
        }
        let mut faces = Vec::new();
        let mut stack = vec![start];
        visited[start] = true;
        while let Some(f) = stack.pop() {
            faces.push(f);
            for nb in he.face_neighbors(f).into_iter().flatten() {
                if !visited[nb] && normals[nb].dot(normals[f]) >= group_cos {
                    visited[nb] = true;
                    stack.push(nb);
                }
            }
        }
        let mut vset = HashSet::new();
        let mut area = 0.0;
        let mut nsum = Vec3::ZERO;
        let mut csum = Vec3::ZERO;
        let mut bmin = Vec3::splat(f64::INFINITY);
        let mut bmax = Vec3::splat(f64::NEG_INFINITY);
        let mut min_pull = f64::INFINITY;
        let mut max_pull = f64::NEG_INFINITY;
        for &fi in &faces {
            let a = he.faces[fi].area;
            area += a;
            nsum = nsum + normals[fi] * a;
            if let Some(c) = mesh.face_centroid(fi) {
                csum = csum + c * a;
            }
            for &vi in &he.face_vertices(fi) {
                vset.insert(vi);
                let p = he.vertices[vi as usize].position;
                bmin = bmin.min(p);
                bmax = bmax.max(p);
                let d = p.dot(pull);
                min_pull = min_pull.min(d);
                max_pull = max_pull.max(d);
            }
        }
        let normal = nsum.normalize_or_zero();
        let centroid = if area > 0.0 { csum / area } else { Vec3::ZERO };
        let mut planar = true;
        for &fi in &faces {
            if normals[fi].dot(normal) < planar_cos {
                planar = false;
                break;
            }
        }
        let mut vertices: Vec<u32> = vset.into_iter().collect();
        vertices.sort_unstable();
        patches.push(Patch {
            faces,
            vertices,
            area,
            normal,
            centroid,
            bounds_min: bmin,
            bounds_max: bmax,
            min_pull,
            max_pull,
            planar,
        });
    }

    // Patch adjacency.
    let mut face_to_patch = vec![usize::MAX; nf];
    for (pi, patch) in patches.iter().enumerate() {
        for &fi in &patch.faces {
            face_to_patch[fi as usize] = pi;
        }
    }
    let mut neighbors: Vec<HashSet<usize>> = vec![HashSet::new(); patches.len()];
    for fi in 0..nf {
        let pi = face_to_patch[fi];
        for nb in he.face_neighbors(fi).into_iter().flatten() {
            let pj = face_to_patch[nb];
            if pj != pi {
                neighbors[pi].insert(pj);
            }
        }
    }

    let part_min = mesh.bounds().min;
    let part_max = mesh.bounds().max;
    let t1 = pull.any_perpendicular();
    let t2 = pull.cross(t1);
    let margin = (part_max - part_min).length().max(1.0) * 0.002;

    let mut features = Vec::new();
    let mut planar_patches = 0;
    let mut cylindrical_patches = 0;

    for (pi, patch) in patches.iter().enumerate() {
        if patch.area < options.min_area || patch.normal.length_sq() < 0.5 {
            continue;
        }
        if patch.planar {
            planar_patches += 1;
            // Pocket / boss / rib / slot candidate: horizontal, interior.
            if patch.normal.dot(pull) < 0.9 {
                continue;
            }
            if touches_lateral_boundary(patch, &part_min, &part_max, t1, t2, margin) {
                continue;
            }
            let mut below = Vec::new();
            let mut above = Vec::new();
            for &nj in &neighbors[pi] {
                let q = &patches[nj];
                let tol = margin.max(1.0e-6);
                if q.max_pull <= patch.max_pull + tol && q.min_pull < patch.min_pull - tol {
                    below.push(q.min_pull);
                } else if q.min_pull >= patch.min_pull - tol && q.max_pull > patch.max_pull + tol {
                    above.push(q.max_pull);
                }
            }
            let elevated = !below.is_empty() && above.is_empty();
            let depressed = !above.is_empty() && below.is_empty();
            if !elevated && !depressed {
                continue;
            }
            let (height, kind_base) = if elevated {
                let base = below.iter().sum::<f64>() / below.len() as f64;
                (patch.centroid.dot(pull) - base, true)
            } else {
                let top = above.iter().sum::<f64>() / above.len() as f64;
                (top - patch.centroid.dot(pull), false)
            };
            if height < options.min_height {
                continue;
            }
            let (length, width) = footprint_dimensions(patch, &he, t1, t2);
            if length <= 0.0 || width <= 0.0 {
                continue;
            }
            let aspect = length.max(width) / length.min(width).max(1.0e-9);
            let kind = match (kind_base, aspect > 2.5) {
                (true, false) => FeatureKind::Boss,
                (true, true) => FeatureKind::Rib,
                (false, false) => FeatureKind::Pocket,
                (false, true) => FeatureKind::Slot,
            };
            features.push(Feature {
                kind,
                faces: patch.faces.iter().map(|&f| f as u32).collect(),
                position: patch.centroid,
                axis: pull,
                diameter: length.min(width),
                depth: if depressed { height } else { 0.0 },
                height: if elevated { height } else { 0.0 },
                length,
                width,
                area: patch.area,
                confidence: 0.9,
            });
            continue;
        }

        // Cylindrical patch. Only concave cylinders become holes; convex
        // cylinders are bosses and are recognized from their top faces instead.
        if let Some(fit) = fit_cylinder(patch, &he, &normals) {
            cylindrical_patches += 1;
            if fit.concave {
                let diameter = fit.radius * 2.0;
                let mut dmin = f64::INFINITY;
                let mut dmax = f64::NEG_INFINITY;
                for &vi in &patch.vertices {
                    let d = he.vertices[vi as usize].position.dot(fit.axis);
                    dmin = dmin.min(d);
                    dmax = dmax.max(d);
                }
                let depth = dmax - dmin;
                if diameter >= options.min_diameter && depth >= options.min_depth {
                    let quality = (1.0 - fit.rms / fit.radius.max(1.0e-9)).clamp(0.0, 1.0);
                    features.push(Feature {
                        kind: FeatureKind::Hole,
                        faces: patch.faces.iter().map(|&f| f as u32).collect(),
                        position: fit.center,
                        axis: fit.axis,
                        diameter,
                        depth,
                        height: 0.0,
                        length: diameter,
                        width: diameter,
                        area: patch.area,
                        confidence: 0.7 + 0.29 * quality,
                    });
                }
            }
        }
    }

    features.sort_by(|a, b| {
        a.kind
            .as_str()
            .cmp(b.kind.as_str())
            .then_with(|| {
                a.position
                    .x
                    .partial_cmp(&b.position.x)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                a.position
                    .y
                    .partial_cmp(&b.position.y)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                a.position
                    .z
                    .partial_cmp(&b.position.z)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    Ok(FeatureReport {
        features,
        patch_count: patches.len(),
        planar_patches,
        cylindrical_patches,
        method: "normal-region patches with plane/cylinder fitting",
    })
}

fn touches_lateral_boundary(
    patch: &Patch,
    part_min: &Vec3,
    part_max: &Vec3,
    t1: Vec3,
    t2: Vec3,
    margin: f64,
) -> bool {
    let (pmin1, pmax1) = project_range(patch, t1);
    let (pmin2, pmax2) = project_range(patch, t2);
    let (part_min1, part_max1) = project_range_bounds(part_min, part_max, t1);
    let (part_min2, part_max2) = project_range_bounds(part_min, part_max, t2);
    pmin1 - part_min1 <= margin
        || part_max1 - pmax1 <= margin
        || pmin2 - part_min2 <= margin
        || part_max2 - pmax2 <= margin
}

fn project_range(patch: &Patch, dir: Vec3) -> (f64, f64) {
    // Patch bounds are axis-aligned; project all eight corners conservatively.
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for i in 0..8 {
        let p = Vec3::new(
            if i & 1 == 0 { patch.bounds_min.x } else { patch.bounds_max.x },
            if i & 2 == 0 { patch.bounds_min.y } else { patch.bounds_max.y },
            if i & 4 == 0 { patch.bounds_min.z } else { patch.bounds_max.z },
        );
        let d = p.dot(dir);
        lo = lo.min(d);
        hi = hi.max(d);
    }
    (lo, hi)
}

fn project_range_bounds(min: &Vec3, max: &Vec3, dir: Vec3) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for i in 0..8 {
        let p = Vec3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        );
        let d = p.dot(dir);
        lo = lo.min(d);
        hi = hi.max(d);
    }
    (lo, hi)
}

fn footprint_dimensions(patch: &Patch, he: &HalfEdgeMesh, t1: Vec3, t2: Vec3) -> (f64, f64) {
    let mut min1 = f64::INFINITY;
    let mut max1 = f64::NEG_INFINITY;
    let mut min2 = f64::INFINITY;
    let mut max2 = f64::NEG_INFINITY;
    for &vi in &patch.vertices {
        let p = he.vertices[vi as usize].position;
        let a = p.dot(t1);
        let b = p.dot(t2);
        min1 = min1.min(a);
        max1 = max1.max(a);
        min2 = min2.min(b);
        max2 = max2.max(b);
    }
    (max1 - min1, max2 - min2)
}

fn fit_cylinder(patch: &Patch, he: &HalfEdgeMesh, normals: &[Vec3]) -> Option<CylinderFit> {
    if patch.faces.len() < 4 {
        return None;
    }
    // Covariance of face normals; the cylinder axis is the null direction.
    let mut cov = [[0.0f64; 3]; 3];
    for &fi in &patch.faces {
        let n = normals[fi as usize];
        let c = [n.x, n.y, n.z];
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] += c[i] * c[j];
            }
        }
    }
    let n = patch.faces.len() as f64;
    for row in &mut cov {
        for v in row {
            *v /= n;
        }
    }
    let (values, vectors) = eigen_sym3(cov);
    let mut order = [0usize, 1, 2];
    order.sort_by(|&a, &b| {
        values[a]
            .partial_cmp(&values[b])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let smallest = values[order[0]].max(0.0);
    let largest = values[order[2]].max(1.0e-12);
    if smallest / largest > 0.02 {
        return None;
    }
    let axis = Vec3::new(vectors[order[0]][0], vectors[order[0]][1], vectors[order[0]][2])
        .normalize_or_zero();
    if axis.length_sq() < 0.5 {
        return None;
    }
    let e1 = axis.any_perpendicular();
    let e2 = axis.cross(e1);

    // Project vertices to the plane and fit a circle (Kasa).
    let origin = patch.centroid;
    let mut pts = Vec::with_capacity(patch.vertices.len());
    for &vi in &patch.vertices {
        let p = he.vertices[vi as usize].position - origin;
        pts.push((p.dot(e1), p.dot(e2)));
    }
    if pts.len() < 4 {
        return None;
    }
    let mut sxx = 0.0;
    let mut sxy = 0.0;
    let mut syy = 0.0;
    let mut sx = 0.0;
    let mut sy = 0.0;
    let mut sxz = 0.0;
    let mut syz = 0.0;
    let mut sz = 0.0;
    for &(x, y) in &pts {
        let z = x * x + y * y;
        sxx += x * x;
        sxy += x * y;
        syy += y * y;
        sx += x;
        sy += y;
        sxz += x * z;
        syz += y * z;
        sz += z;
    }
    let nn = pts.len() as f64;
    let a = [[sxx, sxy, sx], [sxy, syy, sy], [sx, sy, nn]];
    let b = [-sxz, -syz, -sz];
    let sol = solve3(a, b)?;
    let cx = -sol[0] * 0.5;
    let cy = -sol[1] * 0.5;
    let r2 = cx * cx + cy * cy - sol[2];
    if !(r2 > 0.0) {
        return None;
    }
    let radius = r2.sqrt();
    if !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let mut rms = 0.0;
    for &(x, y) in &pts {
        let d = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt() - radius;
        rms += d * d;
    }
    rms = (rms / nn).sqrt();
    if rms > (radius * 0.04).max(0.05) {
        return None;
    }
    let center = origin + e1 * cx + e2 * cy;

    // Concavity: normals pointing toward the axis mean a hole.
    let mut sign = 0.0;
    for &fi in &patch.faces {
        let centroid = he.face_points(fi as usize).into_iter().fold(Vec3::ZERO, |a, b| a + b) / 3.0;
        let radial = (centroid - center).project_on_plane(axis);
        sign += he.faces[fi as usize].normal.dot(radial) * he.faces[fi as usize].area;
    }
    Some(CylinderFit {
        axis,
        center,
        radius,
        rms,
        concave: sign < 0.0,
    })
}

fn eigen_sym3(m: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut a = m;
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..64 {
        let mut p = 0;
        let mut q = 1;
        let mut max = a[0][1].abs();
        for (i, j) in [(0, 2), (1, 2)] {
            if a[i][j].abs() > max {
                max = a[i][j].abs();
                p = i;
                q = j;
            }
        }
        if max < 1.0e-15 {
            break;
        }
        let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
        let t = if theta >= 0.0 {
            1.0 / (theta + (theta * theta + 1.0).sqrt())
        } else {
            -1.0 / (-theta + (theta * theta + 1.0).sqrt())
        };
        let c = 1.0 / (t * t + 1.0).sqrt();
        let s = t * c;
        let app = a[p][p];
        let aqq = a[q][q];
        let apq = a[p][q];
        a[p][p] = app - t * apq;
        a[q][q] = aqq + t * apq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for k in 0..3 {
            if k != p && k != q {
                let akp = a[k][p];
                let akq = a[k][q];
                a[k][p] = c * akp - s * akq;
                a[p][k] = a[k][p];
                a[k][q] = s * akp + c * akq;
                a[q][k] = a[k][q];
            }
            let vkp = v[k][p];
            let vkq = v[k][q];
            v[k][p] = c * vkp - s * vkq;
            v[k][q] = s * vkp + c * vkq;
        }
    }
    ([a[0][0], a[1][1], a[2][2]], v)
}

fn solve3(m: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if !det.is_finite() || det.abs() < 1.0e-14 {
        return None;
    }
    let inv = 1.0 / det;
    let x = (b[0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (b[1] * m[2][2] - m[1][2] * b[2])
        + m[0][2] * (b[1] * m[2][1] - m[1][1] * b[2]))
        * inv;
    let y = (m[0][0] * (b[1] * m[2][2] - m[1][2] * b[2])
        - b[0] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * b[2] - b[1] * m[2][0]))
        * inv;
    let z = (m[0][0] * (m[1][1] * b[2] - b[1] * m[2][1])
        - m[0][1] * (m[1][0] * b[2] - b[1] * m[2][0])
        + b[0] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]))
        * inv;
    Some([x, y, z])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_mesh::primitives;

    fn kinds(mesh: &Mesh) -> Vec<FeatureKind> {
        recognize(mesh, FeatureOptions::default())
            .unwrap()
            .features
            .iter()
            .map(|f| f.kind)
            .collect()
    }

    #[test]
    fn recognizes_through_hole() {
        let m = primitives::plate_with_circular_hole(20.0, 20.0, 4.0, 3.0, 64).unwrap();
        let report = recognize(&m, FeatureOptions::default()).unwrap();
        assert_eq!(report.features.len(), 1, "{:?}", report.features);
        let f = &report.features[0];
        assert_eq!(f.kind, FeatureKind::Hole);
        assert!((f.diameter - 6.0).abs() < 0.05, "d={}", f.diameter);
        assert!((f.depth - 4.0).abs() < 0.05, "depth={}", f.depth);
    }

    #[test]
    fn recognizes_pocket_and_slot() {
        let pocket = primitives::plate_with_rect_pocket(20.0, 20.0, 6.0, 8.0, 6.0, 2.0, 64).unwrap();
        let k = kinds(&pocket);
        assert_eq!(k, vec![FeatureKind::Pocket]);
        let slot = primitives::plate_with_rect_pocket(20.0, 20.0, 6.0, 14.0, 3.0, 2.0, 64).unwrap();
        let k = kinds(&slot);
        assert_eq!(k, vec![FeatureKind::Slot]);
    }

    #[test]
    fn recognizes_boss_and_rib() {
        let boss = primitives::plate_with_boss(20.0, 20.0, 4.0, 2.5, 3.0, 64).unwrap();
        let k = kinds(&boss);
        assert_eq!(k, vec![FeatureKind::Boss]);
        let rib = primitives::plate_with_rib(30.0, 20.0, 4.0, 3.0, 20.0, 5.0, 64).unwrap();
        let k = kinds(&rib);
        assert_eq!(k, vec![FeatureKind::Rib]);
    }

    #[test]
    fn plain_box_has_no_features() {
        let m = primitives::box_mesh(Vec3::new(20.0, 20.0, 10.0)).unwrap();
        let report = recognize(&m, FeatureOptions::default()).unwrap();
        assert!(report.features.is_empty(), "{:?}", report.features);
    }

    #[test]
    fn labeled_corpus_precision_and_recall() {
        let mut corpus: Vec<(Mesh, Option<FeatureKind>)> = Vec::new();
        for (w, r) in [(20.0, 2.0), (30.0, 4.0), (25.0, 3.0)] {
            corpus.push((
                primitives::plate_with_circular_hole(w, w, 5.0, r, 64).unwrap(),
                Some(FeatureKind::Hole),
            ));
        }
        for (pw, pd) in [(8.0, 6.0), (10.0, 7.0), (6.0, 5.0)] {
            corpus.push((
                primitives::plate_with_rect_pocket(24.0, 24.0, 6.0, pw, pd, 2.0, 64).unwrap(),
                Some(FeatureKind::Pocket),
            ));
        }
        for (r, h) in [(2.0, 2.0), (3.0, 4.0), (2.5, 5.0)] {
            corpus.push((
                primitives::plate_with_boss(24.0, 24.0, 4.0, r, h, 64).unwrap(),
                Some(FeatureKind::Boss),
            ));
        }
        for (rl, rh) in [(16.0, 3.0), (20.0, 5.0), (12.0, 2.0)] {
            corpus.push((
                primitives::plate_with_rib(30.0, 24.0, 4.0, rh, rl, 4.0, 64).unwrap(),
                Some(FeatureKind::Rib),
            ));
        }
        for (sl, sw) in [(14.0, 3.0), (16.0, 4.0), (12.0, 2.5)] {
            corpus.push((
                primitives::plate_with_rect_pocket(24.0, 24.0, 6.0, sl, sw, 2.0, 64).unwrap(),
                Some(FeatureKind::Slot),
            ));
        }
        corpus.push((primitives::box_mesh(Vec3::new(20.0, 20.0, 10.0)).unwrap(), None));

        let mut tp = 0usize;
        let mut fp = 0usize;
        let mut fneg = 0usize;
        for (mesh, expected) in &corpus {
            let report = recognize(mesh, FeatureOptions::default()).unwrap();
            match expected {
                Some(kind) => {
                    if report.features.iter().any(|f| f.kind == *kind) {
                        tp += 1;
                    } else {
                        fneg += 1;
                    }
                    fp += report
                        .features
                        .iter()
                        .filter(|f| f.kind != *kind)
                        .count();
                }
                None => fp += report.features.len(),
            }
        }
        let precision = tp as f64 / (tp + fp) as f64;
        let recall = tp as f64 / (tp + fneg) as f64;
        assert!(precision >= 0.95, "precision={precision} tp={tp} fp={fp}");
        assert!(recall >= 0.95, "recall={recall} tp={tp} fn={fneg}");
    }
}
