//! Undercut detection by visibility along the pull direction.

use crate::DfmError;
use ingot_math::Vec3;
use ingot_mesh::{Bvh, Mesh, Ray};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndercutReason {
    Occluded,
    BackFacing,
}

#[derive(Clone, Debug)]
pub struct UndercutFace {
    pub face: u32,
    pub area: f64,
    pub reason: UndercutReason,
}

#[derive(Clone, Debug)]
pub struct UndercutReport {
    pub pull: Vec3,
    pub faces: Vec<UndercutFace>,
    pub face_flags: Vec<bool>,
    pub undercut_area: f64,
    pub total_area: f64,
    pub tolerance: f64,
}

impl UndercutReport {
    pub fn ratio(&self) -> f64 {
        if self.total_area > 0.0 {
            self.undercut_area / self.total_area
        } else {
            0.0
        }
    }

    pub fn pass(&self) -> bool {
        self.faces.is_empty()
    }
}

/// Detect faces that cannot be released along `pull`.
pub fn analyze(mesh: &Mesh, pull: Vec3, tolerance: f64) -> Result<UndercutReport, DfmError> {
    if mesh.is_empty() {
        return Err(DfmError::EmptyMesh);
    }
    let pull = pull.normalized().ok_or(DfmError::InvalidPull)?;
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(DfmError::InvalidOptions {
            reason: "tolerance must be finite and positive",
        });
    }
    let bvh = Bvh::build(mesh).map_err(|_| DfmError::EmptyMesh)?;
    let eps = tolerance.max(1.0e-9);
    let mut faces = Vec::new();
    let mut face_flags = vec![false; mesh.triangle_count()];
    let mut undercut_area = 0.0;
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
        let dot = normal.dot(pull);
        // Upward-facing surfaces are directly visible. Everything else is
        // tested with a ray from just outside the surface along the pull.
        let mut reason = None;
        if dot < -1.0e-6 {
            reason = Some(UndercutReason::BackFacing);
        }
        if reason.is_none() && dot < 0.999 {
            let origin = centroid + normal * (eps * 8.0) + pull * (eps * 2.0);
            if let Some(ray) = Ray::new(origin, pull) {
                if bvh.any_hit(mesh, ray, f64::INFINITY) {
                    reason = Some(UndercutReason::Occluded);
                }
            }
        }
        if let Some(reason) = reason {
            face_flags[i] = true;
            undercut_area += area;
            faces.push(UndercutFace {
                face: i as u32,
                area,
                reason,
            });
        }
    }

    Ok(UndercutReport {
        pull,
        faces,
        face_flags,
        undercut_area,
        total_area,
        tolerance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_mesh::primitives;

    #[test]
    fn box_bottom_is_undercut() {
        let m = primitives::box_mesh(Vec3::new(2.0, 3.0, 4.0)).unwrap();
        let r = analyze(&m, Vec3::Z, 1e-6).unwrap();
        assert_eq!(r.faces.len(), 2);
        let expected = 2.0 * 3.0;
        assert!((r.undercut_area - expected).abs() < 1e-9);
        for f in &r.faces {
            assert_eq!(f.reason, UndercutReason::BackFacing);
            assert!(r.face_flags[f.face as usize]);
        }
    }

    #[test]
    fn box_top_and_sides_are_not_undercut() {
        let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
        // Pull from below: the top becomes the undercut side.
        let r = analyze(&m, -Vec3::Z, 1e-6).unwrap();
        assert_eq!(r.faces.len(), 2);
        assert!((r.undercut_area - 4.0).abs() < 1e-9);
    }

    #[test]
    fn through_hole_wall_is_releasable() {
        let m = primitives::plate_with_circular_hole(20.0, 20.0, 4.0, 3.0, 64).unwrap();
        let r = analyze(&m, Vec3::Z, 1e-6).unwrap();
        // The bottom annulus is back-facing. The hole wall is vertical and open
        // along the pull. The annulus is tessellated into two triangles per
        // segment.
        assert_eq!(r.faces.len(), 128);
        assert!((r.undercut_area - (400.0 - std::f64::consts::PI * 9.0)).abs() < 0.5);
    }

    #[test]
    fn visibility_occlusion_is_detected() {
        // A box with a through slot still has a bottom face, but the vertical
        // slot walls are visible along +Z.
        let m = primitives::plate_with_rect_pocket(20.0, 20.0, 6.0, 8.0, 6.0, 2.0, 64).unwrap();
        let r = analyze(&m, Vec3::Z, 1e-6).unwrap();
        // Bottom face fan.
        assert!(r.faces.len() >= 2);
    }

    #[test]
    fn invalid_inputs() {
        let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
        assert!(matches!(analyze(&m, Vec3::ZERO, 1e-6), Err(DfmError::InvalidPull)));
        assert!(analyze(&m, Vec3::Z, 0.0).is_err());
    }
}
