//! Mesh booleans (union, subtract, intersect) using a bounded BSP arrangement.
//!
//! Inputs must be closed, outward-oriented two-manifolds. The output is
//! independently validated before it is returned. If validation fails the call
//! returns a typed error instead of claiming a watertight result.

use crate::arrangement::{ArrangementError, BspLimits, BspTree, Polygon};
use crate::classify::{edge_diagnostics, volume, EdgeDiagnostics};
use ingot_math::Vec3;
use ingot_mesh::{is_watertight_independent, Mesh, MeshError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanOp {
    Union,
    Subtract,
    Intersect,
}

impl std::fmt::Display for BooleanOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BooleanOp::Union => write!(f, "union"),
            BooleanOp::Subtract => write!(f, "subtract"),
            BooleanOp::Intersect => write!(f, "intersect"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BooleanOptions {
    /// Relative split tolerance. The absolute epsilon is this value times the
    /// combined bounds diagonal, with a floor of this value.
    pub epsilon: f64,
    pub validate: bool,
    pub max_input_triangles: usize,
    pub limits: BspLimits,
}

impl Default for BooleanOptions {
    fn default() -> Self {
        Self {
            epsilon: 1.0e-7,
            validate: true,
            max_input_triangles: 250_000,
            limits: BspLimits::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BooleanError {
    EmptyInput { which: &'static str },
    NotWatertightInput {
        which: &'static str,
        diagnostics: EdgeDiagnostics,
    },
    TooManyInputTriangles { which: &'static str, count: usize, limit: usize },
    DegenerateInput { which: &'static str },
    Csg(ArrangementError),
    Mesh(MeshError),
    NonWatertightOutput { diagnostics: EdgeDiagnostics },
    NonPositiveVolume { volume: f64 },
    InvalidOptions { reason: &'static str },
}

impl std::fmt::Display for BooleanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BooleanError::EmptyInput { which } => write!(f, "input {which} is empty"),
            BooleanError::NotWatertightInput { which, diagnostics } => write!(
                f,
                "input {which} is not watertight: {} boundary edges, {} non-manifold edges",
                diagnostics.boundary_edges, diagnostics.non_manifold_edges
            ),
            BooleanError::TooManyInputTriangles { which, count, limit } => write!(
                f,
                "input {which} has {count} triangles, limit is {limit}"
            ),
            BooleanError::DegenerateInput { which } => {
                write!(f, "input {which} contains only degenerate triangles")
            }
            BooleanError::Csg(e) => write!(f, "arrangement error: {e}"),
            BooleanError::Mesh(e) => write!(f, "mesh error: {e}"),
            BooleanError::NonWatertightOutput { diagnostics } => write!(
                f,
                "boolean output failed watertight validation: {} boundary, {} non-manifold, {} inconsistent directed edges",
                diagnostics.boundary_edges,
                diagnostics.non_manifold_edges,
                diagnostics.inconsistent_directed_edges
            ),
            BooleanError::NonPositiveVolume { volume } => {
                write!(f, "boolean output has non-positive volume {volume}")
            }
            BooleanError::InvalidOptions { reason } => write!(f, "invalid options: {reason}"),
        }
    }
}

impl std::error::Error for BooleanError {}

impl From<ArrangementError> for BooleanError {
    fn from(e: ArrangementError) -> Self {
        BooleanError::Csg(e)
    }
}

impl From<MeshError> for BooleanError {
    fn from(e: MeshError) -> Self {
        BooleanError::Mesh(e)
    }
}

/// Result of a successful boolean operation.
#[derive(Clone, Debug)]
pub struct BooleanResult {
    pub mesh: Mesh,
    pub op: BooleanOp,
    pub volume: f64,
    pub input_volumes: (f64, f64),
    pub epsilon: f64,
    pub watertight: bool,
    pub diagnostics: EdgeDiagnostics,
    pub triangles: usize,
}

/// Union of two closed meshes.
pub fn union(a: &Mesh, b: &Mesh) -> Result<BooleanResult, BooleanError> {
    boolean(a, b, BooleanOp::Union, BooleanOptions::default())
}

/// `a` minus `b`.
pub fn subtract(a: &Mesh, b: &Mesh) -> Result<BooleanResult, BooleanError> {
    boolean(a, b, BooleanOp::Subtract, BooleanOptions::default())
}

/// Intersection of two closed meshes.
pub fn intersect(a: &Mesh, b: &Mesh) -> Result<BooleanResult, BooleanError> {
    boolean(a, b, BooleanOp::Intersect, BooleanOptions::default())
}

pub fn boolean(
    a: &Mesh,
    b: &Mesh,
    op: BooleanOp,
    options: BooleanOptions,
) -> Result<BooleanResult, BooleanError> {
    validate_options(&options)?;
    for (mesh, which) in [(a, "a"), (b, "b")] {
        if mesh.is_empty() {
            return Err(BooleanError::EmptyInput { which });
        }
        if mesh.triangle_count() > options.max_input_triangles {
            return Err(BooleanError::TooManyInputTriangles {
                which,
                count: mesh.triangle_count(),
                limit: options.max_input_triangles,
            });
        }
        if !is_watertight_independent(mesh) {
            return Err(BooleanError::NotWatertightInput {
                which,
                diagnostics: edge_diagnostics(mesh),
            });
        }
    }

    let bounds = {
        let mut bounds = a.bounds();
        bounds.expand(b.bounds());
        bounds
    };
    let diagonal = bounds.diagonal().max(1.0);
    let eps = (options.epsilon * diagonal).max(1.0e-12);

    let polys_a = mesh_to_polygons(a, "a")?;
    let polys_b = mesh_to_polygons(b, "b")?;
    if polys_a.is_empty() {
        return Err(BooleanError::DegenerateInput { which: "a" });
    }
    if polys_b.is_empty() {
        return Err(BooleanError::DegenerateInput { which: "b" });
    }

    let mut node_a = BspTree::build(polys_a, eps, options.limits)?;
    let mut node_b = BspTree::build(polys_b, eps, options.limits)?;

    match op {
        BooleanOp::Union => {
            node_a.clip_to(&node_b, eps, options.limits)?;
            node_b.clip_to(&node_a, eps, options.limits)?;
            node_b.invert();
            node_b.clip_to(&node_a, eps, options.limits)?;
            node_b.invert();
            let mut incoming = Vec::new();
            node_b.all_polygons(&mut incoming, options.limits.max_polygons)?;
            node_a.merge(incoming, eps, options.limits)?;
        }
        BooleanOp::Subtract => {
            node_a.invert();
            node_a.clip_to(&node_b, eps, options.limits)?;
            node_b.clip_to(&node_a, eps, options.limits)?;
            node_b.invert();
            node_b.clip_to(&node_a, eps, options.limits)?;
            node_b.invert();
            let mut incoming = Vec::new();
            node_b.all_polygons(&mut incoming, options.limits.max_polygons)?;
            node_a.merge(incoming, eps, options.limits)?;
            node_a.invert();
        }
        BooleanOp::Intersect => {
            node_a.invert();
            node_b.clip_to(&node_a, eps, options.limits)?;
            node_b.invert();
            node_a.clip_to(&node_b, eps, options.limits)?;
            node_b.clip_to(&node_a, eps, options.limits)?;
            let mut incoming = Vec::new();
            node_b.all_polygons(&mut incoming, options.limits.max_polygons)?;
            node_a.merge(incoming, eps, options.limits)?;
            node_a.invert();
        }
    }

    let mut polygons = Vec::new();
    node_a.all_polygons(&mut polygons, options.limits.max_polygons)?;
    let mesh = polygons_to_mesh(&polygons, eps, options.limits)?;
    let diagnostics = edge_diagnostics(&mesh);
    let vol = volume(&mesh);
    if options.validate && !diagnostics.is_closed_oriented() {
        return Err(BooleanError::NonWatertightOutput { diagnostics });
    }
    if vol <= 0.0 {
        return Err(BooleanError::NonPositiveVolume { volume: vol });
    }
    Ok(BooleanResult {
        mesh,
        op,
        volume: vol,
        input_volumes: (a.volume(), b.volume()),
        epsilon: eps,
        watertight: diagnostics.is_closed_oriented(),
        diagnostics,
        triangles: polygons.len(),
    })
}

fn validate_options(options: &BooleanOptions) -> Result<(), BooleanError> {
    if !options.epsilon.is_finite() || options.epsilon <= 0.0 {
        return Err(BooleanError::InvalidOptions {
            reason: "epsilon must be finite and positive",
        });
    }
    if options.max_input_triangles == 0 {
        return Err(BooleanError::InvalidOptions {
            reason: "max_input_triangles must be positive",
        });
    }
    Ok(())
}

fn mesh_to_polygons(mesh: &Mesh, which: &'static str) -> Result<Vec<Polygon>, BooleanError> {
    let mut out = Vec::with_capacity(mesh.triangle_count());
    for i in 0..mesh.triangle_count() {
        let Some([a, b, c]) = mesh.triangle_points(i) else {
            continue;
        };
        if !a.is_finite() || !b.is_finite() || !c.is_finite() {
            return Err(BooleanError::DegenerateInput { which });
        }
        if let Some(p) = Polygon::new(vec![a, b, c]) {
            out.push(p);
        }
    }
    Ok(out)
}

fn polygons_to_mesh(
    polygons: &[Polygon],
    eps: f64,
    limits: BspLimits,
) -> Result<Mesh, BooleanError> {
    if polygons.len() > limits.max_polygons {
        return Err(BooleanError::Csg(ArrangementError::PolygonLimit));
    }
    let weld_tol = (eps * 0.25).max(1.0e-9);
    let repaired = repair_t_junctions(polygons, weld_tol, limits);
    let mut mesh = Mesh::new();
    for poly in &repaired {
        if poly.vertices.len() < 3 || poly.vertices.len() > limits.max_vertices {
            continue;
        }
        let mut indices = Vec::with_capacity(poly.vertices.len());
        for &v in &poly.vertices {
            if !v.is_finite() {
                continue;
            }
            indices.push(mesh.add_vertex(v)?);
        }
        if indices.len() < 3 {
            continue;
        }
        let tris = triangulate_polygon(&poly.vertices, poly.plane.normal, eps);
        for [a, b, c] in tris {
            let ia = *indices
                .get(index_of_vertex(&poly.vertices, a))
                .unwrap_or(&indices[0]);
            let ib = *indices
                .get(index_of_vertex(&poly.vertices, b))
                .unwrap_or(&indices[0]);
            let ic = *indices
                .get(index_of_vertex(&poly.vertices, c))
                .unwrap_or(&indices[0]);
            let pa = mesh.position(ia as usize).unwrap_or(Vec3::ZERO);
            let pb = mesh.position(ib as usize).unwrap_or(Vec3::ZERO);
            let pc = mesh.position(ic as usize).unwrap_or(Vec3::ZERO);
            if (pb - pa).cross(pc - pa).length_sq() > (eps * 0.25).powi(2) {
                mesh.add_triangle(ia, ib, ic)?;
            }
        }
    }
    mesh.weld(weld_tol)?;
    mesh.remove_degenerate(weld_tol);
    mesh.compact();
    Ok(mesh)
}

fn index_of_vertex(vertices: &[Vec3], v: Vec3) -> usize {
    vertices
        .iter()
        .position(|p| p.distance_sq(v) <= 1.0e-24)
        .unwrap_or(0)
}

/// Ear-clipping triangulation that preserves collinear boundary vertices
/// introduced by T-junction repair.
fn triangulate_polygon(vertices: &[Vec3], normal: Vec3, eps: f64) -> Vec<[Vec3; 3]> {
    let n = vertices.len();
    if n < 3 {
        return Vec::new();
    }
    let axis = {
        let a = normal.abs();
        if a.x >= a.y && a.x >= a.z {
            0
        } else if a.y >= a.z {
            1
        } else {
            2
        }
    };
    let u = (axis + 1) % 3;
    let v = (axis + 2) % 3;
    let p2 = |p: Vec3| (p.component(u), p.component(v));
    let cross2 = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let mut area2 = 0.0;
    for i in 0..n {
        let a = p2(vertices[i]);
        let b = p2(vertices[(i + 1) % n]);
        area2 += a.0 * b.1 - a.1 * b.0;
    }
    let orient = if area2 >= 0.0 { 1.0 } else { -1.0 };
    let area_eps = (eps * eps).max(1.0e-24);
    let mut remaining: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let mut guard = 0;
    while remaining.len() > 3 && guard < n * n + 8 {
        guard += 1;
        let m = remaining.len();
        let mut ear = None;
        for k in 0..m {
            let ip = remaining[(k + m - 1) % m];
            let ic = remaining[k];
            let inx = remaining[(k + 1) % m];
            let a = p2(vertices[ip]);
            let b = p2(vertices[ic]);
            let c = p2(vertices[inx]);
            let cr = cross2(a, b, c) * orient;
            if cr <= area_eps {
                continue;
            }
            let mut contains = false;
            for &other in &remaining {
                if other == ip || other == ic || other == inx {
                    continue;
                }
                let p = p2(vertices[other]);
                let c1 = cross2(a, b, p) * orient;
                let c2 = cross2(b, c, p) * orient;
                let c3 = cross2(c, a, p) * orient;
                if c1 >= -area_eps && c2 >= -area_eps && c3 >= -area_eps {
                    contains = true;
                    break;
                }
            }
            if !contains {
                ear = Some((k, [vertices[ip], vertices[ic], vertices[inx]]));
                break;
            }
        }
        match ear {
            Some((k, tri)) => {
                out.push(tri);
                remaining.remove(k);
            }
            None => break,
        }
    }
    if remaining.len() == 3 {
        out.push([
            vertices[remaining[0]],
            vertices[remaining[1]],
            vertices[remaining[2]],
        ]);
    } else if out.is_empty() {
        // Fallback fan for pathological input; validation will reject it if it
        // leaves a crack.
        for k in 1..n - 1 {
            out.push([vertices[0], vertices[k], vertices[k + 1]]);
        }
    }
    out
}

/// Split long polygon edges at output vertices that lie on them. BSP clipping
/// creates T-junctions; without this zipper step the result has boundary edges
/// even though its volume is correct.
fn repair_t_junctions(polygons: &[Polygon], tol: f64, limits: BspLimits) -> Vec<Polygon> {
    // Unique vertex set with a spatial hash.
    let inv = 1.0 / (tol * 4.0).max(1.0e-12);
    let mut buckets: std::collections::HashMap<(i64, i64, i64), Vec<u32>> =
        std::collections::HashMap::new();
    let mut unique: Vec<Vec3> = Vec::new();
    let tol2 = tol * tol;
    for poly in polygons {
        for &v in &poly.vertices {
            let key = (
                (v.x * inv).floor() as i64,
                (v.y * inv).floor() as i64,
                (v.z * inv).floor() as i64,
            );
            let mut found = false;
            'search: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(b) = buckets.get(&(key.0 + dx, key.1 + dy, key.2 + dz)) {
                            for &i in b {
                                if unique[i as usize].distance_sq(v) <= tol2 {
                                    found = true;
                                    break 'search;
                                }
                            }
                        }
                    }
                }
            }
            if !found {
                let i = unique.len() as u32;
                unique.push(v);
                buckets.entry(key).or_default().push(i);
            }
        }
    }

    // Sort unique points by x for edge candidate lookup.
    let mut sorted: Vec<u32> = (0..unique.len() as u32).collect();
    sorted.sort_by(|&a, &b| {
        unique[a as usize]
            .x
            .partial_cmp(&unique[b as usize].x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let xs: Vec<f64> = sorted.iter().map(|&i| unique[i as usize].x).collect();

    let mut out = Vec::with_capacity(polygons.len());
    for poly in polygons {
        let n = poly.vertices.len();
        if n < 3 {
            continue;
        }
        let mut vertices = Vec::with_capacity(n + 4);
        for i in 0..n {
            let a = poly.vertices[i];
            let b = poly.vertices[(i + 1) % n];
            vertices.push(a);
            let ab = b - a;
            let len2 = ab.length_sq();
            if len2 <= tol2 {
                continue;
            }
            let lo = a.x.min(b.x) - tol;
            let hi = a.x.max(b.x) + tol;
            let start = xs.partition_point(|&x| x < lo);
            let end = xs.partition_point(|&x| x <= hi);
            let mut insertions: Vec<(f64, Vec3)> = Vec::new();
            for &idx in &sorted[start..end] {
                let v = unique[idx as usize];
                if v.distance_sq(a) <= tol2 || v.distance_sq(b) <= tol2 {
                    continue;
                }
                let t = (v - a).dot(ab) / len2;
                if t <= 1.0e-9 || t >= 1.0 - 1.0e-9 {
                    continue;
                }
                let closest = a + ab * t;
                if closest.distance_sq(v) <= tol2 {
                    insertions.push((t, v));
                }
            }
            insertions.sort_by(|x, y| {
                x.0.partial_cmp(&y.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            for (_, v) in insertions {
                vertices.push(v);
            }
        }
        if vertices.len() > limits.max_vertices {
            out.push(poly.clone());
            continue;
        }
        match Polygon::new(vertices) {
            Some(p) => out.push(p),
            None => out.push(poly.clone()),
        }
    }
    out
}

/// Convenience: boolean two boxes represented by their sizes and centers.
pub fn boxes(
    a_size: Vec3,
    a_center: Vec3,
    b_size: Vec3,
    b_center: Vec3,
    op: BooleanOp,
) -> Result<BooleanResult, BooleanError> {
    let mut a = ingot_mesh::primitives::box_mesh(a_size)?;
    a.transform(|p| p + a_center)?;
    let mut b = ingot_mesh::primitives::box_mesh(b_size)?;
    b.transform(|p| p + b_center)?;
    boolean(&a, &b, op, BooleanOptions::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_mesh::primitives;

    fn shifted_box(size: Vec3, center: Vec3) -> Mesh {
        let mut m = primitives::box_mesh(size).unwrap();
        m.transform(|p| p + center).unwrap();
        m
    }

    #[test]
    fn overlapping_box_union_volume() {
        let a = shifted_box(Vec3::new(4.0, 4.0, 4.0), Vec3::ZERO);
        let b = shifted_box(Vec3::new(4.0, 4.0, 4.0), Vec3::new(2.0, 0.0, 0.0));
        let r = boolean(&a, &b, BooleanOp::Union, BooleanOptions::default()).unwrap();
        assert!(r.watertight, "{:?}", r.diagnostics);
        assert!((r.volume - 96.0).abs() < 1e-6, "vol={}", r.volume);
    }

    #[test]
    fn overlapping_box_intersection_volume() {
        let a = shifted_box(Vec3::new(4.0, 4.0, 4.0), Vec3::ZERO);
        let b = shifted_box(Vec3::new(4.0, 4.0, 4.0), Vec3::new(2.0, 0.0, 0.0));
        let r = boolean(&a, &b, BooleanOp::Intersect, BooleanOptions::default()).unwrap();
        assert!(r.watertight, "{:?}", r.diagnostics);
        assert!((r.volume - 32.0).abs() < 1e-6, "vol={}", r.volume);
    }

    #[test]
    fn subtract_creates_cavity() {
        let a = shifted_box(Vec3::new(6.0, 6.0, 6.0), Vec3::ZERO);
        let b = shifted_box(Vec3::new(2.0, 2.0, 2.0), Vec3::ZERO);
        let r = boolean(&a, &b, BooleanOp::Subtract, BooleanOptions::default()).unwrap();
        assert!(r.watertight, "{:?}", r.diagnostics);
        assert!((r.volume - 208.0).abs() < 1e-6, "vol={}", r.volume);
    }

    #[test]
    fn coplanar_stacked_union() {
        let a = shifted_box(Vec3::new(2.0, 2.0, 2.0), Vec3::new(0.0, 0.0, -1.0));
        let b = shifted_box(Vec3::new(2.0, 2.0, 2.0), Vec3::new(0.0, 0.0, 1.0));
        let r = boolean(&a, &b, BooleanOp::Union, BooleanOptions::default()).unwrap();
        assert!(r.watertight, "{:?}", r.diagnostics);
        assert!((r.volume - 16.0).abs() < 1e-6, "vol={}", r.volume);
    }

    #[test]
    fn cylinder_through_plate() {
        let plate = primitives::box_mesh(Vec3::new(20.0, 20.0, 4.0)).unwrap();
        let mut hole = primitives::cylinder(3.0, 10.0, 96).unwrap();
        hole.transform(|p| p).unwrap();
        let r = boolean(&plate, &hole, BooleanOp::Subtract, BooleanOptions::default()).unwrap();
        let expected = 20.0 * 20.0 * 4.0 - std::f64::consts::PI * 9.0 * 4.0;
        assert!(r.watertight, "{:?}", r.diagnostics);
        assert!((r.volume / expected - 1.0).abs() < 5e-3, "vol={}", r.volume);
    }

    #[test]
    fn bsp_clip_classifies_outside_and_inside() {
        let b = shifted_box(Vec3::splat(2.0), Vec3::ZERO);
        let polys = mesh_to_polygons(&b, "b").unwrap();
        let tree = BspTree::build(polys, 1e-7, BspLimits::default()).unwrap();
        let outside = Polygon::new(vec![
            Vec3::new(3.0, -0.5, -0.5),
            Vec3::new(3.0, 0.5, -0.5),
            Vec3::new(3.0, 0.5, 0.5),
            Vec3::new(3.0, -0.5, 0.5),
        ]).unwrap();
        let inside = Polygon::new(vec![
            Vec3::new(0.0, -0.5, -0.5),
            Vec3::new(0.0, 0.5, -0.5),
            Vec3::new(0.0, 0.5, 0.5),
            Vec3::new(0.0, -0.5, 0.5),
        ]).unwrap();
        let kept = tree.clip_polygons(vec![outside], 1e-7, BspLimits::default()).unwrap();
        assert!(!kept.is_empty(), "outside polygon was removed");
        let kept = tree.clip_polygons(vec![inside], 1e-7, BspLimits::default()).unwrap();
        assert!(kept.is_empty(), "inside polygon survived: {}", kept.len());
    }

    #[test]
    fn non_watertight_input_is_refused() {
        let mut open = Mesh::new();
        open.add_vertex(Vec3::ZERO).unwrap();
        open.add_vertex(Vec3::X).unwrap();
        open.add_vertex(Vec3::Y).unwrap();
        open.add_triangle(0, 1, 2).unwrap();
        let b = shifted_box(Vec3::splat(2.0), Vec3::ZERO);
        let err = boolean(&open, &b, BooleanOp::Union, BooleanOptions::default()).unwrap_err();
        assert!(matches!(err, BooleanError::NotWatertightInput { which: "a", .. }));
    }

    #[test]
    fn thousand_face_boolean_is_watertight() {
        let outer = primitives::cylinder(5.0, 20.0, 256).unwrap();
        let inner = primitives::cylinder(3.0, 30.0, 128).unwrap();
        assert!(outer.triangle_count() + inner.triangle_count() >= 1000);
        let r = boolean(&outer, &inner, BooleanOp::Subtract, BooleanOptions::default()).unwrap();
        assert!(r.watertight, "{:?}", r.diagnostics);
        let expected = std::f64::consts::PI * (25.0 - 9.0) * 20.0;
        assert!((r.volume / expected - 1.0).abs() < 5e-3, "vol={}", r.volume);
    }

    #[test]
    fn invalid_options_are_rejected() {
        let a = shifted_box(Vec3::splat(2.0), Vec3::ZERO);
        let b = shifted_box(Vec3::splat(2.0), Vec3::new(1.0, 0.0, 0.0));
        let o = BooleanOptions {
            epsilon: 0.0,
            ..BooleanOptions::default()
        };
        assert!(matches!(
            boolean(&a, &b, BooleanOp::Union, o),
            Err(BooleanError::InvalidOptions { .. })
        ));
    }
}
