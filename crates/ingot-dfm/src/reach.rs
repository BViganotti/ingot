//! Tool reachability along the pull direction for a cylindrical cutter.

use crate::DfmError;
use ingot_math::Vec3;
use ingot_mesh::{Bvh, Mesh, Ray};

#[derive(Clone, Debug)]
pub struct ReachReport {
    pub pull: Vec3,
    pub tool_radius: f64,
    pub blocked_faces: Vec<u32>,
    pub face_flags: Vec<bool>,
    pub reachable_area: f64,
    pub blocked_area: f64,
    pub total_area: f64,
    pub tolerance: f64,
}

impl ReachReport {
    pub fn blocked_ratio(&self) -> f64 {
        if self.total_area > 0.0 {
            self.blocked_area / self.total_area
        } else {
            0.0
        }
    }
}

/// Check whether a cylindrical tool can approach each face along `pull`.
///
/// A face is reachable when the tool centerline and eight points on the tool
/// circle can travel along the pull without intersecting the part.
pub fn analyze(
    mesh: &Mesh,
    pull: Vec3,
    tool_radius: f64,
    tolerance: f64,
) -> Result<ReachReport, DfmError> {
    if mesh.is_empty() {
        return Err(DfmError::EmptyMesh);
    }
    let pull = pull.normalized().ok_or(DfmError::InvalidPull)?;
    if !tool_radius.is_finite() || tool_radius < 0.0 {
        return Err(DfmError::InvalidOptions {
            reason: "tool radius must be finite and non-negative",
        });
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(DfmError::InvalidOptions {
            reason: "tolerance must be finite and positive",
        });
    }
    let bvh = Bvh::build(mesh).map_err(|_| DfmError::EmptyMesh)?;
    let eps = tolerance.max(1.0e-9);
    let t1 = pull.any_perpendicular();
    let t2 = pull.cross(t1);
    let mut blocked_faces = Vec::new();
    let mut face_flags = vec![false; mesh.triangle_count()];
    let mut reachable_area = 0.0;
    let mut blocked_area = 0.0;
    let mut total_area = 0.0;

    for i in 0..mesh.triangle_count() {
        let area = mesh.face_area(i);
        total_area += area;
        let Some(normal) = mesh.face_normal(i) else {
            continue;
        };
        let Some(centroid) = mesh.face_centroid(i) else {
            continue;
        };
        // Place the tool center one radius off the surface along its normal so
        // the swept cutter touches the sample instead of straddling it.
        let base = centroid + normal * (tool_radius + eps * 8.0);
        let mut blocked = normal.dot(pull) < -1.0e-6;
        if !blocked {
            let offsets: [Vec3; 9] = [
                Vec3::ZERO,
                t1 * tool_radius,
                -t1 * tool_radius,
                t2 * tool_radius,
                -t2 * tool_radius,
                (t1 + t2).normalize_or_zero() * tool_radius,
                (t1 - t2).normalize_or_zero() * tool_radius,
                (-t1 + t2).normalize_or_zero() * tool_radius,
                (-t1 - t2).normalize_or_zero() * tool_radius,
            ];
            for offset in offsets {
                let origin = base + offset;
                if let Some(ray) = Ray::new(origin, pull) {
                    if bvh.any_hit(mesh, ray, f64::INFINITY) {
                        blocked = true;
                        break;
                    }
                }
            }
        }
        if blocked {
            face_flags[i] = true;
            blocked_faces.push(i as u32);
            blocked_area += area;
        } else {
            reachable_area += area;
        }
    }

    Ok(ReachReport {
        pull,
        tool_radius,
        blocked_faces,
        face_flags,
        reachable_area,
        blocked_area,
        total_area,
        tolerance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_mesh::primitives;

    #[test]
    fn box_top_is_reachable_bottom_is_not() {
        let m = primitives::box_mesh(Vec3::new(10.0, 10.0, 4.0)).unwrap();
        let r = analyze(&m, Vec3::Z, 0.5, 1e-6).unwrap();
        assert!(r.blocked_area > 0.0);
        assert!(r.reachable_area > r.blocked_area);
        // Bottom face is blocked; top is reachable.
        let top_face = (0..m.triangle_count())
            .find(|&i| m.face_normal(i).unwrap().dot(Vec3::Z) > 0.9)
            .unwrap();
        let bottom_face = (0..m.triangle_count())
            .find(|&i| m.face_normal(i).unwrap().dot(Vec3::Z) < -0.9)
            .unwrap();
        assert!(!r.face_flags[top_face]);
        assert!(r.face_flags[bottom_face]);
    }

    #[test]
    fn larger_tool_blocks_more() {
        let m = primitives::plate_with_boss(30.0, 30.0, 4.0, 3.0, 6.0, 64).unwrap();
        let small = analyze(&m, Vec3::Z, 0.5, 1e-6).unwrap();
        let large = analyze(&m, Vec3::Z, 5.0, 1e-6).unwrap();
        assert!(large.blocked_area >= small.blocked_area);
    }

    #[test]
    fn invalid_inputs() {
        let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
        assert!(matches!(analyze(&m, Vec3::ZERO, 1.0, 1e-6), Err(DfmError::InvalidPull)));
        assert!(analyze(&m, Vec3::Z, -1.0, 1e-6).is_err());
        assert!(analyze(&m, Vec3::Z, 1.0, 0.0).is_err());
    }
}
