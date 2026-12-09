//! Wall-thickness analysis using multi-ray inward sampling with curvature-aware
//! direction spread.
//!
//! Definition: at a surface sample, thickness is the shortest distance from the
//! sample point to another surface point along a set of inward directions. The
//! primary direction is the inward face normal; additional directions sample a
//! cone whose angle grows with local normal variation. The reported value is
//! the minimum over the directions, which is conservative for thin walls.
//!
//! The mesh must be a closed, outward-oriented two-manifold. No result is
//! produced for open or non-manifold input.

use crate::raycast::{FieldError, RayCaster};
use ingot_math::{Tolerance, Vec3};
use ingot_mesh::{is_watertight_independent, Bvh, Mesh, Ray};

/// Analysis options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThicknessOptions {
    pub max_samples: usize,
    /// Directions per sample, from 1 to 9. Values are clamped into this range.
    pub ray_count: usize,
    /// Maximum half-angle of the sampling cone in radians.
    pub cone_angle: f64,
    /// Thickness below this value is counted as a DFM concern.
    pub threshold: f64,
    pub tolerance: Tolerance,
}

impl Default for ThicknessOptions {
    fn default() -> Self {
        Self {
            max_samples: 20_000,
            ray_count: 5,
            cone_angle: 0.30,
            threshold: 1.0,
            tolerance: Tolerance::default(),
        }
    }
}

impl ThicknessOptions {
    pub fn validate(&self) -> Result<(), ThicknessError> {
        if self.max_samples == 0 || self.max_samples > 2_000_000 {
            return Err(ThicknessError::InvalidOptions {
                reason: "max_samples must be in 1..=2,000,000",
            });
        }
        if !self.cone_angle.is_finite() || self.cone_angle < 0.0 || self.cone_angle > 1.4 {
            return Err(ThicknessError::InvalidOptions {
                reason: "cone_angle must be in [0, 1.4] radians",
            });
        }
        if !self.threshold.is_finite() || self.threshold < 0.0 {
            return Err(ThicknessError::InvalidOptions {
                reason: "threshold must be finite and non-negative",
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ThicknessError {
    EmptyMesh,
    NotWatertight,
    InvalidOptions { reason: &'static str },
    NoValidSamples,
    InsufficientCoverage { valid: usize, total: usize },
    Field(FieldError),
}

impl std::fmt::Display for ThicknessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThicknessError::EmptyMesh => write!(f, "mesh is empty"),
            ThicknessError::NotWatertight => {
                write!(f, "thickness analysis requires a closed, outward-oriented mesh")
            }
            ThicknessError::InvalidOptions { reason } => write!(f, "invalid options: {reason}"),
            ThicknessError::NoValidSamples => write!(f, "no valid thickness samples"),
            ThicknessError::InsufficientCoverage { valid, total } => write!(
                f,
                "only {valid} of {total} samples produced a thickness measurement"
            ),
            ThicknessError::Field(e) => write!(f, "field error: {e}"),
        }
    }
}

impl std::error::Error for ThicknessError {}

/// A single measurement.
#[derive(Clone, Copy, Debug)]
pub struct ThicknessSample {
    pub face: u32,
    pub position: Vec3,
    pub normal: Vec3,
    /// Local curvature proxy: maximum angle between face normal and vertex
    /// normals, in radians.
    pub curvature: f64,
    /// Shortest measured thickness, or `f64::NAN` when no opposite surface was
    /// found in any tested direction.
    pub thickness: f64,
    /// The direction that produced the minimum.
    pub direction: Vec3,
}

/// Aggregate statistics over valid samples.
#[derive(Clone, Debug, PartialEq)]
pub struct ThicknessStats {
    pub samples: usize,
    pub valid: usize,
    pub invalid: usize,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub median: f64,
    pub p05: f64,
    pub p95: f64,
    pub threshold: f64,
    pub below_threshold: usize,
    pub below_ratio: f64,
    pub tolerance: f64,
    /// At least 80% of requested samples produced a measurement.
    pub trusted: bool,
}

/// Full analysis result.
#[derive(Clone, Debug)]
pub struct ThicknessResult {
    pub samples: Vec<ThicknessSample>,
    /// Per-face thickness, `NaN` for unmeasured or un-sampled faces.
    pub face_thickness: Vec<f64>,
    pub stats: ThicknessStats,
    pub options: ThicknessOptions,
    pub method: &'static str,
}

/// Run wall-thickness analysis on a closed mesh.
pub fn analyze(mesh: &Mesh, options: ThicknessOptions) -> Result<ThicknessResult, ThicknessError> {
    options.validate()?;
    if mesh.is_empty() {
        return Err(ThicknessError::EmptyMesh);
    }
    if !is_watertight_independent(mesh) {
        return Err(ThicknessError::NotWatertight);
    }
    let bvh = Bvh::build(mesh).map_err(|_| ThicknessError::EmptyMesh)?;
    let caster = RayCaster {
        mesh,
        bvh: bvh.clone(),
        tolerance: options.tolerance,
    };
    if caster.classify(mesh.surface_centroid()) == crate::raycast::PointClass::Outside {
        // A surface centroid can legitimately fall outside a highly concave
        // part; only reject when the winding number also indicates no solid.
        if caster.winding_number(mesh.surface_centroid()).abs() < 0.5
            && mesh.signed_volume() <= 0.0
        {
            return Err(ThicknessError::NotWatertight);
        }
    }

    let vertex_normals = mesh.vertex_normals();
    let mut areas = Vec::with_capacity(mesh.triangle_count());
    let mut cumulative = Vec::with_capacity(mesh.triangle_count());
    let mut total_area = 0.0;
    for i in 0..mesh.triangle_count() {
        let a = mesh.face_area(i);
        total_area += a;
        areas.push(a);
        cumulative.push(total_area);
    }
    if !(total_area > 0.0) {
        return Err(ThicknessError::EmptyMesh);
    }

    let face_count = mesh.triangle_count();
    let target = options.max_samples.min(face_count.max(1));
    let mut face_thickness = vec![f64::NAN; face_count];
    let mut samples = Vec::with_capacity(target);
    let mut state = 0x1234_5678_9abc_def0u64;

    for s in 0..target {
        let face = if target >= face_count {
            s
        } else {
            // Area-stratified selection.
            let target_area = total_area * (s as f64 + 0.5) / target as f64;
            match cumulative.binary_search_by(|v| {
                v.partial_cmp(&target_area).unwrap_or(std::cmp::Ordering::Equal)
            }) {
                Ok(i) => i,
                Err(i) => i.min(face_count - 1),
            }
        };
        let Some([a, b, c]) = mesh.triangle_points(face) else {
            continue;
        };
        let Some(normal) = mesh.face_normal(face) else {
            continue;
        };
        // Deterministic barycentric jitter inside the triangle.
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let jitter = (state >> 11) as f64 / (1u64 << 53) as f64;
        let (u, v) = jitter_weights(jitter);
        let position = a * (1.0 - u - v) + b * u + c * v;
        let vn = [
            vertex_normals[mesh.triangle(face).unwrap()[0] as usize],
            vertex_normals[mesh.triangle(face).unwrap()[1] as usize],
            vertex_normals[mesh.triangle(face).unwrap()[2] as usize],
        ];
        let mut curvature: f64 = 0.0;
        for n in vn {
            if n.length_sq() > 0.5 {
                curvature = curvature.max(normal.dot(n).clamp(-1.0, 1.0).acos());
            }
        }
        let (thickness, direction) = measure(
            mesh,
            &bvh,
            face as u32,
            position,
            normal,
            curvature,
            &options,
        );
        face_thickness[face] = thickness;
        samples.push(ThicknessSample {
            face: face as u32,
            position,
            normal,
            curvature,
            thickness,
            direction,
        });
    }

    let mut valid_values: Vec<f64> = samples
        .iter()
        .filter(|s| s.thickness.is_finite() && s.thickness > 0.0)
        .map(|s| s.thickness)
        .collect();
    let valid = valid_values.len();
    if valid == 0 {
        return Err(ThicknessError::NoValidSamples);
    }
    valid_values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let stats = ThicknessStats {
        samples: samples.len(),
        valid,
        invalid: samples.len() - valid,
        min: valid_values[0],
        max: *valid_values.last().unwrap(),
        mean: valid_values.iter().sum::<f64>() / valid as f64,
        median: percentile(&valid_values, 0.5),
        p05: percentile(&valid_values, 0.05),
        p95: percentile(&valid_values, 0.95),
        threshold: options.threshold,
        below_threshold: valid_values
            .iter()
            .filter(|&&v| v < options.threshold)
            .count(),
        below_ratio: valid_values
            .iter()
            .filter(|&&v| v < options.threshold)
            .count() as f64
            / valid as f64,
        tolerance: options.tolerance.linear,
        trusted: valid * 5 >= samples.len() * 4,
    };
    Ok(ThicknessResult {
        samples,
        face_thickness,
        stats,
        options,
        method: "inward multi-ray minimum with curvature-scaled cone",
    })
}

fn jitter_weights(r: f64) -> (f64, f64) {
    // Stratified point in a triangle via the square-root map.
    let u = r.sqrt();
    let v = r * 3.0 % 1.0;
    (u * (1.0 - v), u * v)
}

fn measure(
    mesh: &Mesh,
    bvh: &Bvh,
    face: u32,
    position: Vec3,
    normal: Vec3,
    curvature: f64,
    options: &ThicknessOptions,
) -> (f64, Vec3) {
    let eps = (options.tolerance.linear * 8.0).max(1.0e-9);
    let origin = position - normal * eps;
    let tangent = normal.any_perpendicular();
    let bitangent = normal.cross(tangent);
    let cone = (options.cone_angle + curvature.min(0.5) * 0.5).min(1.4);
    let ray_count = options.ray_count.clamp(1, 9);
    let mut best = f64::INFINITY;
    let mut best_dir = -normal;
    for k in 0..ray_count {
        let dir = if k == 0 {
            -normal
        } else {
            let pair = (k + 1) / 2;
            let angle = cone * pair as f64 / ((ray_count / 2).max(1)) as f64;
            let tangent_dir = match k % 4 {
                1 => tangent,
                2 => -tangent,
                3 => bitangent,
                _ => -bitangent,
            };
            (-normal * angle.cos() + tangent_dir * angle.sin()).normalize_or_zero()
        };
        if dir.length_sq() < 0.5 {
            continue;
        }
        let Some(ray) = Ray::new(origin, dir) else {
            continue;
        };
        let hits = bvh.raycast_all(mesh, ray);
        for hit in hits {
            if hit.triangle == face || hit.t <= eps * 0.25 {
                continue;
            }
            // Only accept a hit on the opposite side of the wall. This rejects
            // tilted rays that graze out through an adjacent side face, which
            // would otherwise report a meaningless near-zero thickness.
            if hit.normal.dot(normal) > -0.5 {
                continue;
            }
            let t = eps + hit.t;
            if t < best {
                best = t;
                best_dir = dir;
            }
            break;
        }
    }
    if best.is_finite() {
        (best, best_dir)
    } else {
        (f64::NAN, best_dir)
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Per-vertex thickness for a heatmap, averaging valid incident face samples.
/// Vertices with no valid incident sample receive `NaN`.
pub fn vertex_heatmap(mesh: &Mesh, result: &ThicknessResult) -> Vec<f64> {
    let mut sums = vec![0.0; mesh.vertex_count()];
    let mut counts = vec![0u32; mesh.vertex_count()];
    for t in 0..mesh.triangle_count() {
        let v = result.face_thickness[t];
        if !v.is_finite() {
            continue;
        }
        for &vi in &mesh.triangle(t).unwrap_or([0, 0, 0]) {
            sums[vi as usize] += v;
            counts[vi as usize] += 1;
        }
    }
    sums.iter()
        .zip(counts.iter())
        .map(|(&s, &c)| if c > 0 { s / c as f64 } else { f64::NAN })
        .collect()
}

/// A normalized heatmap value in `[0,1]`: 0 is at or below `low`, 1 at or above
/// `high`. `NaN` stays `NaN`.
pub fn normalize_thickness(value: f64, low: f64, high: f64) -> f64 {
    if !value.is_finite() {
        return f64::NAN;
    }
    if high <= low {
        return 0.0;
    }
    ((value - low) / (high - low)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_mesh::primitives;
    use ingot_math::Vec3;

    fn run(mesh: &Mesh) -> ThicknessResult {
        analyze(
            mesh,
            ThicknessOptions {
                max_samples: 50_000,
                ..ThicknessOptions::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn hollow_box_wall_is_exact() {
        let m = primitives::hollow_box(Vec3::new(20.0, 20.0, 20.0), 2.0).unwrap();
        let r = run(&m);
        assert!(r.stats.trusted);
        assert!((r.stats.min - 2.0).abs() < 0.01, "min={}", r.stats.min);
        // Samples near the outer corners see the full 20 mm corner block; the
        // median and 5th percentile still recover the nominal 2 mm wall.
        assert!((r.stats.median - 2.0).abs() < 0.05, "median={}", r.stats.median);
        assert!((r.stats.p05 - 2.0).abs() < 0.05, "p05={}", r.stats.p05);
    }

    #[test]
    fn tube_wall_is_exact() {
        let m = primitives::tube(8.0, 6.5, 20.0, 128).unwrap();
        let r = run(&m);
        assert!((r.stats.min - 1.5).abs() < 0.01, "min={}", r.stats.min);
        // Top and bottom annuli legitimately measure the tube height.
        assert!(r.stats.max > 10.0);
    }

    #[test]
    fn plate_hole_limiting_wall_is_reported() {
        let m = primitives::plate_with_circular_hole(20.0, 20.0, 4.0, 3.0, 128).unwrap();
        let r = run(&m);
        // Outer wall to hole wall is 7 mm; plate thickness is 4 mm.
        assert!((r.stats.min - 4.0).abs() < 0.05, "min={}", r.stats.min);
        assert!(r.stats.max > 6.0);
    }

    #[test]
    fn open_mesh_is_rejected() {
        let mut m = Mesh::new();
        m.add_vertex(Vec3::ZERO).unwrap();
        m.add_vertex(Vec3::X).unwrap();
        m.add_vertex(Vec3::Y).unwrap();
        m.add_triangle(0, 1, 2).unwrap();
        assert_eq!(
            analyze(&m, ThicknessOptions::default()).unwrap_err(),
            ThicknessError::NotWatertight
        );
    }

    #[test]
    fn invalid_options_are_rejected() {
        let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
        let mut o = ThicknessOptions::default();
        o.max_samples = 0;
        assert!(analyze(&m, o).is_err());
        o.max_samples = 10;
        o.cone_angle = 3.0;
        assert!(analyze(&m, o).is_err());
        o.cone_angle = 0.1;
        o.threshold = f64::NAN;
        assert!(analyze(&m, o).is_err());
    }

    #[test]
    fn heatmap_and_normalization() {
        let m = primitives::hollow_box(Vec3::new(10.0, 10.0, 10.0), 1.0).unwrap();
        let r = run(&m);
        let heat = vertex_heatmap(&m, &r);
        assert_eq!(heat.len(), m.vertex_count());
        assert!(heat.iter().all(|v| !v.is_nan()));
        assert_eq!(normalize_thickness(0.5, 1.0, 3.0), 0.0);
        assert_eq!(normalize_thickness(2.0, 1.0, 3.0), 0.5);
        assert_eq!(normalize_thickness(4.0, 1.0, 3.0), 1.0);
        assert!(normalize_thickness(f64::NAN, 1.0, 3.0).is_nan());
    }

    #[test]
    fn fifty_analytic_parts_within_tolerance() {
        let mut parts: Vec<(Mesh, f64, &str)> = Vec::new();
        for size in [10.0, 20.0, 30.0] {
            for t in [0.5, 1.0, 2.0, 3.0] {
                parts.push((
                    primitives::hollow_box(Vec3::splat(size), t).unwrap(),
                    t,
                    "hollow box",
                ));
            }
        }
        for r in [4.0, 6.0, 8.0] {
            for t in [0.5, 1.0, 2.0] {
                for h in [10.0, 20.0] {
                    parts.push((
                        primitives::tube(r, r - t, h, 96).unwrap(),
                        t,
                        "tube",
                    ));
                }
            }
        }
        for w in [20.0, 30.0] {
            for h in [4.0, 6.0] {
                for radius in [2.0, 3.0, 5.0] {
                    parts.push((
                        primitives::plate_with_circular_hole(w, w, h, radius, 128).unwrap(),
                        h.min(w * 0.5 - radius),
                        "plate with hole",
                    ));
                }
            }
        }
        for s in [10.0, 20.0, 30.0] {
            for t in [0.25, 0.5, 1.0, 2.0] {
                parts.push((
                    primitives::hollow_box(Vec3::new(s, s * 1.5, s * 0.75), t).unwrap(),
                    t,
                    "rectangular shell",
                ));
            }
        }
        assert!(parts.len() >= 50);
        for (i, (mesh, expected, label)) in parts.iter().enumerate() {
            let r = run(mesh);
            let measured = r.stats.min;
            assert!(
                (measured - expected).abs() <= 0.01,
                "part {i} ({label}) expected {expected}, measured {measured}"
            );
        }
    }
}
