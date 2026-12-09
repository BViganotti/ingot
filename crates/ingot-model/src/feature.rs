//! Parametric features and the ordered feature tree.
//!
//! A feature is a sketch-driven extrude or revolve. The tree applies a base
//! feature and then union/subtract/intersect features in order, rebuilding the
//! solid from parameters each time.

use crate::sketch::{ensure_ccw, signed_area2, Sketch, SketchError};
use crate::ModelError;
use ingot_math::Vec2;
use ingot_math::Vec3;
use ingot_mesh::Mesh;

#[derive(Clone, Debug, PartialEq)]
pub enum ShapeKind {
    Extrude {
        sketch: Sketch,
        height: f64,
        circle_segments: usize,
    },
    Revolve {
        sketch: Sketch,
        angle_deg: f64,
        segments: usize,
        circle_segments: usize,
    },
}

impl ShapeKind {
    pub fn extrude(sketch: Sketch, height: f64) -> Self {
        Self::Extrude {
            sketch,
            height,
            circle_segments: 64,
        }
    }

    pub fn revolve(sketch: Sketch, angle_deg: f64, segments: usize) -> Self {
        Self::Revolve {
            sketch,
            angle_deg,
            segments,
            circle_segments: 64,
        }
    }

    pub fn build(&self) -> Result<Mesh, ModelError> {
        match self {
            ShapeKind::Extrude {
                sketch,
                height,
                circle_segments,
            } => extrude(sketch, *height, *circle_segments),
            ShapeKind::Revolve {
                sketch,
                angle_deg,
                segments,
                circle_segments,
            } => revolve(sketch, *angle_deg, *segments, *circle_segments),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureOp {
    Base,
    Add,
    Subtract,
    Intersect,
}

impl FeatureOp {
    pub fn as_str(self) -> &'static str {
        match self {
            FeatureOp::Base => "base",
            FeatureOp::Add => "add",
            FeatureOp::Subtract => "subtract",
            FeatureOp::Intersect => "intersect",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Feature {
    pub name: String,
    pub op: FeatureOp,
    pub shape: ShapeKind,
    pub enabled: bool,
}

impl Feature {
    pub fn new(name: impl Into<String>, op: FeatureOp, shape: ShapeKind) -> Self {
        Self {
            name: name.into(),
            op,
            shape,
            enabled: true,
        }
    }

    pub fn as_str(&self) -> &'static str {
        self.op.as_str()
    }
}

#[derive(Clone, Debug, Default)]
pub struct FeatureTree {
    pub features: Vec<Feature>,
}

impl FeatureTree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, feature: Feature) {
        self.features.push(feature);
    }

    /// Rebuild the entire tree. See [`crate::rebuild`].
    pub fn rebuild(&self) -> Result<crate::rebuild::RebuildResult, ModelError> {
        crate::rebuild::rebuild(self)
    }

    /// A plate with a cylindrical through hole: the canonical demo tree.
    pub fn plate_with_hole(
        plate: Vec2,
        thickness: f64,
        hole_radius: f64,
    ) -> Result<Self, ModelError> {
        use ingot_math::Frame;
        let base = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, plate.x, plate.y)?;
        let hole = Sketch::circle(Frame::WORLD_XY, Vec2::ZERO, hole_radius)?;
        let mut tree = Self::new();
        tree.push(Feature::new(
            "plate",
            FeatureOp::Base,
            ShapeKind::extrude(base, thickness),
        ));
        tree.push(Feature::new(
            "through hole",
            FeatureOp::Subtract,
            ShapeKind::extrude(hole, thickness * 3.0),
        ));
        Ok(tree)
    }
}

/// Extrude a closed sketch profile along its local z axis.
pub fn extrude(sketch: &Sketch, height: f64, circle_segments: usize) -> Result<Mesh, ModelError> {
    if !height.is_finite() || height == 0.0 {
        return Err(ModelError::InvalidParameter {
            reason: "extrude height must be finite and non-zero",
        });
    }
    let mut loops = sketch.loops(circle_segments)?;
    if loops.len() != 1 {
        return Err(ModelError::Unsupported {
            reason: "extrude requires exactly one closed profile",
        });
    }
    let mut profile = loops.remove(0);
    if profile.len() < 3 {
        return Err(ModelError::Sketch(SketchError::NoProfile));
    }
    ensure_ccw(&mut profile);
    let area2 = signed_area2(&profile);
    if area2.abs() < 1.0e-12 {
        return Err(ModelError::Sketch(SketchError::DegenerateProfile));
    }
    let tris = triangulate2d(&profile);
    if tris.is_empty() {
        return Err(ModelError::Sketch(SketchError::DegenerateProfile));
    }

    let mut mesh = Mesh::with_capacity(profile.len() * 2, profile.len() * 4);
    let z = sketch.frame.z * height;
    let mut bottom = Vec::with_capacity(profile.len());
    let mut top = Vec::with_capacity(profile.len());
    for p in &profile {
        let world = sketch.frame.to_world(*p);
        bottom.push(mesh.add_vertex(world)?);
        top.push(mesh.add_vertex(world + z)?);
    }
    for [a, b, c] in tris {
        // Bottom cap faces -z, top cap faces +z.
        mesh.add_triangle(bottom[a], bottom[c], bottom[b])?;
        mesh.add_triangle(top[a], top[b], top[c])?;
    }
    let n = profile.len();
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_triangle(bottom[i], bottom[j], top[j])?;
        mesh.add_triangle(bottom[i], top[j], top[i])?;
    }
    mesh.weld(1.0e-9)?;
    mesh.remove_degenerate(1.0e-12);
    if mesh.signed_volume() < 0.0 {
        mesh.flip();
    }
    mesh.check_closed(1.0e-9)?;
    Ok(mesh)
}

/// Revolve a closed sketch profile around the local y axis.
///
/// The profile must lie strictly on one side of the axis (`x > 0`).
pub fn revolve(
    sketch: &Sketch,
    angle_deg: f64,
    segments: usize,
    circle_segments: usize,
) -> Result<Mesh, ModelError> {
    if !angle_deg.is_finite() || angle_deg <= 0.0 || angle_deg > 360.0 {
        return Err(ModelError::InvalidParameter {
            reason: "revolve angle must be in (0, 360]",
        });
    }
    if !(8..=2048).contains(&segments) {
        return Err(ModelError::InvalidParameter {
            reason: "revolve segments must be in 8..=2048",
        });
    }
    let mut loops = sketch.loops(circle_segments)?;
    if loops.len() != 1 {
        return Err(ModelError::Unsupported {
            reason: "revolve requires exactly one closed profile",
        });
    }
    let mut profile = loops.remove(0);
    if profile.len() < 3 {
        return Err(ModelError::Sketch(SketchError::NoProfile));
    }
    ensure_ccw(&mut profile);
    let min_x = profile.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    if min_x <= 1.0e-9 {
        return Err(ModelError::Unsupported {
            reason: "revolve profile must lie strictly away from the axis",
        });
    }
    let full = (angle_deg - 360.0).abs() < 1.0e-9;
    let arc = angle_deg.to_radians();
    let ring_count = if full { segments } else { segments + 1 };
    let mut rings: Vec<Vec<u32>> = Vec::with_capacity(ring_count);
    let mut mesh = Mesh::with_capacity(profile.len() * ring_count, profile.len() * ring_count * 6);
    for j in 0..ring_count {
        let theta = arc * j as f64 / segments as f64;
        let (s, c) = theta.sin_cos();
        let mut ring = Vec::with_capacity(profile.len());
        for p in &profile {
            let world = sketch.frame.origin
                + sketch.frame.y * p.y
                + (sketch.frame.x * c + sketch.frame.z * s) * p.x;
            ring.push(mesh.add_vertex(world)?);
        }
        rings.push(ring);
    }
    let n = profile.len();
    for j in 0..segments {
        let j2 = if full { (j + 1) % segments } else { j + 1 };
        for i in 0..n {
            let i2 = (i + 1) % n;
            let p00 = rings[j][i];
            let p10 = rings[j][i2];
            let p11 = rings[j2][i2];
            let p01 = rings[j2][i];
            mesh.add_triangle(p00, p10, p11)?;
            mesh.add_triangle(p00, p11, p01)?;
        }
    }
    if !full {
        // Caps at both ends of the swept sector.
        let tris = triangulate2d(&profile);
        for [a, b, c] in &tris {
            mesh.add_triangle(rings[0][*a], rings[0][*c], rings[0][*b])?;
        }
        let last = rings.len() - 1;
        for [a, b, c] in &tris {
            mesh.add_triangle(rings[last][*a], rings[last][*b], rings[last][*c])?;
        }
    }
    mesh.weld(1.0e-9)?;
    mesh.remove_degenerate(1.0e-12);
    if mesh.signed_volume() < 0.0 {
        mesh.flip();
    }
    mesh.check_closed(1.0e-9)?;
    Ok(mesh)
}

fn triangulate2d(points: &[Vec2]) -> Vec<[usize; 3]> {
    let n = points.len();
    if n < 3 {
        return Vec::new();
    }
    let area2 = signed_area2(points);
    let orient = if area2 >= 0.0 { 1.0 } else { -1.0 };
    let eps = 1.0e-12;
    let cross = |a: Vec2, b: Vec2, c: Vec2| (b - a).cross(c - a);
    let mut remaining: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let mut guard = 0;
    while remaining.len() > 3 && guard < n * n + 8 {
        guard += 1;
        let m = remaining.len();
        let mut found = None;
        for k in 0..m {
            let ip = remaining[(k + m - 1) % m];
            let ic = remaining[k];
            let inx = remaining[(k + 1) % m];
            let a = points[ip];
            let b = points[ic];
            let c = points[inx];
            if cross(a, b, c) * orient <= eps {
                continue;
            }
            let mut inside = false;
            for &other in &remaining {
                if other == ip || other == ic || other == inx {
                    continue;
                }
                let p = points[other];
                let c1 = cross(a, b, p) * orient;
                let c2 = cross(b, c, p) * orient;
                let c3 = cross(c, a, p) * orient;
                if c1 >= -eps && c2 >= -eps && c3 >= -eps {
                    inside = true;
                    break;
                }
            }
            if !inside {
                found = Some((k, [ip, ic, inx]));
                break;
            }
        }
        match found {
            Some((k, tri)) => {
                out.push(tri);
                remaining.remove(k);
            }
            None => return Vec::new(),
        }
    }
    if remaining.len() == 3 {
        out.push([remaining[0], remaining[1], remaining[2]]);
    }
    if out.len() != n.saturating_sub(2) {
        return Vec::new();
    }
    out
}

/// Convenience builder for a parametric plate with a hole.
pub fn plate_with_hole_mesh(
    width: f64,
    depth: f64,
    thickness: f64,
    hole_radius: f64,
) -> Result<Mesh, ModelError> {
    let tree = FeatureTree::plate_with_hole(
        Vec2::new(width, depth),
        thickness,
        hole_radius,
    )?;
    Ok(tree.rebuild()?.mesh)
}

/// Local helper used by tests and the Studio part library.
pub fn translate(mesh: &mut Mesh, offset: Vec3) -> Result<(), ModelError> {
    mesh.transform(|p| p + offset)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_math::Frame;
    use ingot_mesh::manifold::analyze;

    #[test]
    fn extrude_rectangle() {
        let s = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 10.0, 6.0).unwrap();
        let m = extrude(&s, 4.0, 64).unwrap();
        assert!((m.volume() - 240.0).abs() < 1e-9);
        assert!(analyze(&m).unwrap().is_watertight());
    }

    #[test]
    fn extrude_circle_is_a_cylinder() {
        let s = Sketch::circle(Frame::WORLD_XY, Vec2::ZERO, 2.0).unwrap();
        let m = extrude(&s, 5.0, 128).unwrap();
        let expected = std::f64::consts::PI * 4.0 * 5.0;
        assert!((m.volume() / expected - 1.0).abs() < 2e-3);
        assert!(analyze(&m).unwrap().is_watertight());
    }

    #[test]
    fn extrude_concave_l_profile() {
        let mut s = Sketch::new(Frame::WORLD_XY);
        let pts = [
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 4.0),
            (4.0, 4.0),
            (4.0, 10.0),
            (0.0, 10.0),
        ];
        for (x, y) in pts {
            s.add_point(Vec2::new(x, y), false).unwrap();
        }
        for i in 0..pts.len() {
            s.add_line(i, (i + 1) % pts.len()).unwrap();
        }
        let m = extrude(&s, 2.0, 64).unwrap();
        let area = 10.0 * 4.0 + 4.0 * 6.0;
        assert!((m.volume() - area * 2.0).abs() < 1e-9);
        assert!(analyze(&m).unwrap().is_watertight());
    }

    #[test]
    fn revolve_rectangle_makes_tube() {
        let s = Sketch::rectangle(Frame::WORLD_XY, Vec2::new(2.5, 0.0), 1.0, 10.0).unwrap();
        let m = revolve(&s, 360.0, 128, 64).unwrap();
        let expected = std::f64::consts::PI * (9.0 - 4.0) * 10.0;
        assert!((m.volume() / expected - 1.0).abs() < 2e-3, "vol={}", m.volume());
        assert!(analyze(&m).unwrap().is_watertight());
    }

    #[test]
    fn partial_revolve_has_caps() {
        let s = Sketch::rectangle(Frame::WORLD_XY, Vec2::new(3.0, 0.0), 1.0, 4.0).unwrap();
        let m = revolve(&s, 180.0, 64, 64).unwrap();
        assert!(analyze(&m).unwrap().is_watertight());
        let expected = std::f64::consts::PI * (3.5 * 3.5 - 2.5 * 2.5) * 4.0 / 2.0;
        assert!((m.volume() / expected - 1.0).abs() < 5e-3);
    }

    #[test]
    fn invalid_shapes_are_refused() {
        let s = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 2.0, 2.0).unwrap();
        assert!(extrude(&s, 0.0, 64).is_err());
        let crossing = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 4.0, 2.0).unwrap();
        assert!(revolve(&crossing, 360.0, 64, 64).is_err());
    }
}
