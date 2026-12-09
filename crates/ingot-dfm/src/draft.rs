//! Draft-angle analysis against an explicit pull direction.

use crate::DfmError;
use ingot_math::Vec3;
use ingot_mesh::Mesh;

/// Draft classification for one face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftStatus {
    Ok,
    LowDraft,
    BackFacing,
}

#[derive(Clone, Debug)]
pub struct FaceDraft {
    pub face: u32,
    pub angle_deg: f64,
    pub normal: Vec3,
    pub area: f64,
    pub status: DraftStatus,
}

#[derive(Clone, Debug)]
pub struct DraftReport {
    pub pull: Vec3,
    pub min_draft_deg: f64,
    pub face_angles_deg: Vec<f64>,
    pub faces: Vec<FaceDraft>,
    pub offending_faces: Vec<u32>,
    pub min_angle_deg: f64,
    pub max_angle_deg: f64,
    pub mean_angle_deg: f64,
    pub offending_area: f64,
    pub total_area: f64,
}

impl DraftReport {
    pub fn pass(&self) -> bool {
        self.offending_faces.is_empty()
    }

    pub fn offending_ratio(&self) -> f64 {
        if self.total_area > 0.0 {
            self.offending_area / self.total_area
        } else {
            0.0
        }
    }
}

/// Compute the draft angle for each face.
///
/// The draft angle is `90 degrees - angle(normal, pull)`. A face parallel to
/// the pull direction has 0 degrees. Faces pointing away from the pull
/// direction have negative draft and are also undercut candidates.
pub fn analyze(
    mesh: &Mesh,
    pull: Vec3,
    min_draft_deg: f64,
) -> Result<DraftReport, DfmError> {
    if mesh.is_empty() {
        return Err(DfmError::EmptyMesh);
    }
    let pull = pull.normalized().ok_or(DfmError::InvalidPull)?;
    if !min_draft_deg.is_finite() || !(-90.0..=90.0).contains(&min_draft_deg) {
        return Err(DfmError::InvalidOptions {
            reason: "min_draft_deg must be in [-90, 90]",
        });
    }
    let mut face_angles_deg = vec![0.0; mesh.triangle_count()];
    let mut faces = Vec::new();
    let mut offending_faces = Vec::new();
    let mut offending_area = 0.0;
    let mut min_angle = f64::INFINITY;
    let mut max_angle = f64::NEG_INFINITY;
    let mut weighted = 0.0;
    let mut total_area = 0.0;

    for i in 0..mesh.triangle_count() {
        let Some(normal) = mesh.face_normal(i) else {
            continue;
        };
        let dot = normal.dot(pull).clamp(-1.0, 1.0);
        let angle = 90.0 - dot.acos().to_degrees();
        let area = mesh.face_area(i);
        let status = if dot < -1.0e-6 {
            DraftStatus::BackFacing
        } else if angle + 1.0e-9 < min_draft_deg {
            DraftStatus::LowDraft
        } else {
            DraftStatus::Ok
        };
        face_angles_deg[i] = angle;
        min_angle = min_angle.min(angle);
        max_angle = max_angle.max(angle);
        weighted += angle * area;
        total_area += area;
        if status != DraftStatus::Ok {
            offending_faces.push(i as u32);
            offending_area += area;
            faces.push(FaceDraft {
                face: i as u32,
                angle_deg: angle,
                normal,
                area,
                status,
            });
        }
    }

    Ok(DraftReport {
        pull,
        min_draft_deg,
        face_angles_deg,
        faces,
        offending_faces,
        min_angle_deg: if min_angle.is_finite() { min_angle } else { 0.0 },
        max_angle_deg: if max_angle.is_finite() { max_angle } else { 0.0 },
        mean_angle_deg: if total_area > 0.0 { weighted / total_area } else { 0.0 },
        offending_area,
        total_area,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_mesh::primitives;

    #[test]
    fn box_side_faces_have_zero_draft() {
        let m = primitives::box_mesh(Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let r = analyze(&m, Vec3::Z, 1.0).unwrap();
        assert!(!r.pass());
        // Four vertical sides plus the back-facing bottom (two triangles each).
        assert_eq!(r.offending_faces.len(), 10);
        assert!((r.min_angle_deg - -90.0).abs() < 1e-9);
        assert!((r.max_angle_deg - 90.0).abs() < 1e-9);
        assert!((r.offending_area - 500.0).abs() < 1e-9);
    }

    #[test]
    fn zero_min_draft_accepts_vertical_faces() {
        let m = primitives::box_mesh(Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let r = analyze(&m, Vec3::Z, 0.0).unwrap();
        // Vertical faces are acceptable at zero draft; the bottom is still
        // back-facing and therefore cannot be released along +Z.
        assert!(!r.pass());
        assert_eq!(r.offending_faces.len(), 2);
    }

    #[test]
    fn bottom_face_is_backfacing() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let r = analyze(&m, Vec3::Z, 0.0).unwrap();
        let back = r
            .faces
            .iter()
            .filter(|f| f.status == DraftStatus::BackFacing)
            .count();
        assert_eq!(back, 2);
        assert!(r.min_angle_deg < -80.0);
    }

    #[test]
    fn pull_direction_is_normalized_and_validated() {
        let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
        let r = analyze(&m, Vec3::new(0.0, 0.0, 7.0), 0.0).unwrap();
        assert!((r.pull - Vec3::Z).length() < 1e-12);
        assert!(matches!(analyze(&m, Vec3::ZERO, 0.0), Err(DfmError::InvalidPull)));
        assert!(analyze(&m, Vec3::Z, f64::NAN).is_err());
    }

    #[test]
    fn tapered_box_has_positive_side_draft() {
        // A frustum has sloped sides.
        let m = primitives::frustum(5.0, 3.0, 10.0, 64).unwrap();
        let r = analyze(&m, Vec3::Z, 0.0).unwrap();
        let side_angles: Vec<f64> = r
            .face_angles_deg
            .iter()
            .copied()
            .filter(|a| a.abs() < 89.0)
            .collect();
        assert!(!side_angles.is_empty());
        assert!(side_angles.iter().all(|a| *a > 5.0));
    }
}
