//! Ray casting, solid classification, and signed distance queries on meshes.

use ingot_math::{Tolerance, Vec3};
use ingot_mesh::{Bvh, Mesh, Ray, RayHit};

/// Result of point classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointClass {
    Inside,
    Outside,
    Boundary,
}

/// Errors from field queries.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldError {
    EmptyMesh,
    NonFinitePoint,
    NotWatertight,
    Unsupported { reason: &'static str },
}

impl std::fmt::Display for FieldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FieldError::EmptyMesh => write!(f, "mesh is empty"),
            FieldError::NonFinitePoint => write!(f, "query point is not finite"),
            FieldError::NotWatertight => write!(f, "mesh is not a closed, oriented solid"),
            FieldError::Unsupported { reason } => write!(f, "unsupported: {reason}"),
        }
    }
}

impl std::error::Error for FieldError {}

/// A mesh paired with its BVH for repeated queries.
pub struct RayCaster<'a> {
    pub mesh: &'a Mesh,
    pub bvh: Bvh,
    pub tolerance: Tolerance,
}

impl<'a> RayCaster<'a> {
    pub fn build(mesh: &'a Mesh, tolerance: Tolerance) -> Result<Self, FieldError> {
        if mesh.is_empty() {
            return Err(FieldError::EmptyMesh);
        }
        let bvh = Bvh::build(mesh).map_err(|_| FieldError::EmptyMesh)?;
        Ok(Self {
            mesh,
            bvh,
            tolerance,
        })
    }

    pub fn nearest_hit(&self, origin: Vec3, dir: Vec3) -> Option<RayHit> {
        let ray = Ray::new(origin, dir)?;
        self.bvh.raycast(self.mesh, ray)
    }

    pub fn all_hits(&self, origin: Vec3, dir: Vec3) -> Vec<RayHit> {
        Ray::new(origin, dir)
            .map(|ray| self.bvh.raycast_all(self.mesh, ray))
            .unwrap_or_default()
    }

    pub fn is_visible(&self, point: Vec3, towards: Vec3) -> bool {
        let Some(ray) = Ray::new(point, towards) else {
            return false;
        };
        !self.bvh.any_hit(self.mesh, ray, f64::INFINITY)
    }

    /// Classify a point using a boundary check, robust ray parity, and a stable
    /// solid-angle winding number as a tie breaker.
    pub fn classify(&self, p: Vec3) -> PointClass {
        if !p.is_finite() {
            return PointClass::Outside;
        }
        if let Some(hit) = self.bvh.closest_point(self.mesh, p, self.tolerance.linear * 4.0) {
            if hit.distance <= self.tolerance.linear {
                return PointClass::Boundary;
            }
        }
        // Three non-axis-aligned directions. Majority vote suppresses rays that
        // graze an edge or vertex.
        let dirs = [
            Vec3::new(0.577_350_269_189_625_8, 0.577_350_269_189_625_8, 0.577_350_269_189_625_8),
            Vec3::new(-0.267_261_241_246_693, 0.534_522_482_493_386, 0.801_783_723_740_079),
            Vec3::new(0.707_106_781_186_547_6, -0.707_106_781_186_547_6, 0.0),
        ];
        let mut inside_votes = 0;
        let mut ambiguous = false;
        for d in dirs {
            match self.parity_result(p, d) {
                Some(true) => inside_votes += 1,
                Some(false) => {}
                None => ambiguous = true,
            }
        }
        if ambiguous || inside_votes == 1 {
            // A ray grazed an edge/vertex, or the rays disagree. Settle it with
            // the exact winding number.
            if self.winding_number(p) > 0.5 {
                PointClass::Inside
            } else {
                PointClass::Outside
            }
        } else if inside_votes >= 2 {
            PointClass::Inside
        } else {
            PointClass::Outside
        }
    }

    /// Parity along a single ray, deduplicating coincident hits at edges.
    /// Returns `None` when the ray hits two surfaces at the same parameter,
    /// which means it grazed an edge and the parity is not trustworthy.
    pub fn parity_result(&self, p: Vec3, dir: Vec3) -> Option<bool> {
        let ray = Ray::new(p, dir)?;
        let hits = self.bvh.raycast_all(self.mesh, ray);
        let eps = self.tolerance.linear;
        let mut count = 0usize;
        let mut last_t = f64::NEG_INFINITY;
        let mut ambiguous = false;
        for hit in hits {
            if hit.t <= eps {
                continue;
            }
            if hit.t - last_t <= eps * 4.0 {
                ambiguous = true;
                continue;
            }
            count += 1;
            last_t = hit.t;
        }
        if ambiguous {
            None
        } else {
            Some(count % 2 == 1)
        }
    }

    /// Parity along a single ray; ambiguous edge hits count as outside.
    pub fn parity_inside(&self, p: Vec3, dir: Vec3) -> bool {
        self.parity_result(p, dir).unwrap_or(false)
    }

    /// Exact sum-of-solid-angles winding number. This is O(triangles) and is
    /// intended for small meshes and tie breaking, not bulk sampling.
    pub fn winding_number(&self, p: Vec3) -> f64 {
        let mut total = 0.0;
        for i in 0..self.mesh.triangle_count() {
            let Some([a, b, c]) = self.mesh.triangle_points(i) else {
                continue;
            };
            total += solid_angle(p, a, b, c);
        }
        total / (4.0 * std::f64::consts::PI)
    }

    /// Closest distance from a point to the surface.
    pub fn distance(&self, p: Vec3) -> f64 {
        self.bvh
            .closest_point(self.mesh, p, f64::INFINITY)
            .map(|h| h.distance)
            .unwrap_or(f64::INFINITY)
    }

    /// Closest surface point and its triangle.
    pub fn closest(&self, p: Vec3) -> Option<(Vec3, u32, f64)> {
        self.bvh
            .closest_point(self.mesh, p, f64::INFINITY)
            .map(|h| (h.point, h.triangle, h.distance))
    }
}

/// Solid angle of triangle `abc` as seen from `p`.
pub fn solid_angle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let va = a - p;
    let vb = b - p;
    let vc = c - p;
    let la = va.length();
    let lb = vb.length();
    let lc = vc.length();
    if la == 0.0 || lb == 0.0 || lc == 0.0 {
        return 0.0;
    }
    let numerator = va.dot(vb.cross(vc));
    let denominator = la * lb * lc
        + va.dot(vb) * lc
        + vb.dot(vc) * la
        + vc.dot(va) * lb;
    let angle = 2.0 * numerator.atan2(denominator);
    if angle.is_finite() {
        angle
    } else {
        0.0
    }
}

/// Cast a ray and return all hits with their triangle ids.
pub fn intersections(mesh: &Mesh, bvh: &Bvh, ray: Ray) -> Vec<RayHit> {
    bvh.raycast_all(mesh, ray)
}

/// A convenience nearest-ray query.
pub fn nearest(mesh: &Mesh, bvh: &Bvh, origin: Vec3, dir: Vec3) -> Option<RayHit> {
    let ray = Ray::new(origin, dir)?;
    bvh.raycast(mesh, ray)
}

/// Classify a point without constructing a [`RayCaster`].
pub fn classify_point(mesh: &Mesh, bvh: &Bvh, p: Vec3, tol: Tolerance) -> PointClass {
    let caster = RayCaster {
        mesh,
        bvh: bvh.clone(),
        tolerance: tol,
    };
    caster.classify(p)
}

/// Sample the signed distance with finite differences.
pub fn gradient(mesh: &Mesh, bvh: &Bvh, p: Vec3, h: f64) -> Vec3 {
    let s = |q: Vec3| {
        bvh.closest_point(mesh, q, f64::INFINITY)
            .map(|hit| {
                let inside = parity_at(mesh, bvh, q, h);
                if inside {
                    -hit.distance
                } else {
                    hit.distance
                }
            })
            .unwrap_or(f64::INFINITY)
    };
    let dx = s(p + Vec3::X * h) - s(p - Vec3::X * h);
    let dy = s(p + Vec3::Y * h) - s(p - Vec3::Y * h);
    let dz = s(p + Vec3::Z * h) - s(p - Vec3::Z * h);
    Vec3::new(dx, dy, dz) / (2.0 * h)
}

fn parity_at(mesh: &Mesh, bvh: &Bvh, p: Vec3, eps: f64) -> bool {
    let ray = Ray::new(p, Vec3::new(0.577_350_269_189_625_8, 0.577_350_269_189_625_8, 0.577_350_269_189_625_8));
    let Some(ray) = ray else {
        return false;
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
    count % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_mesh::primitives;

    #[test]
    fn box_inside_outside_boundary() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let caster = RayCaster::build(&m, Tolerance::default()).unwrap();
        assert_eq!(caster.classify(Vec3::ZERO), PointClass::Inside);
        assert_eq!(caster.classify(Vec3::new(3.0, 0.0, 0.0)), PointClass::Outside);
        assert_eq!(caster.classify(Vec3::new(1.0, 0.0, 0.0)), PointClass::Boundary);
        assert_eq!(caster.classify(Vec3::new(1.0, 0.0, 1.0)), PointClass::Boundary);
    }

    #[test]
    fn hollow_box_cavity_is_outside() {
        let m = primitives::hollow_box(Vec3::new(10.0, 10.0, 10.0), 1.0).unwrap();
        let caster = RayCaster::build(&m, Tolerance::default()).unwrap();
        assert_eq!(caster.classify(Vec3::ZERO), PointClass::Outside);
        assert_eq!(caster.classify(Vec3::new(3.9, 0.0, 0.0)), PointClass::Outside);
        assert_eq!(caster.classify(Vec3::new(4.5, 0.0, 0.0)), PointClass::Inside);
        assert_eq!(caster.classify(Vec3::new(5.0, 0.0, 0.0)), PointClass::Boundary);
    }

    #[test]
    fn winding_number_of_box() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let caster = RayCaster::build(&m, Tolerance::default()).unwrap();
        assert!((caster.winding_number(Vec3::ZERO) - 1.0).abs() < 1e-12);
        assert!(caster.winding_number(Vec3::new(5.0, 0.0, 0.0)).abs() < 1e-12);
    }

    #[test]
    fn sphere_classification_and_distance() {
        let m = primitives::sphere(2.0, 24, 32).unwrap();
        let caster = RayCaster::build(&m, Tolerance::default()).unwrap();
        assert_eq!(caster.classify(Vec3::ZERO), PointClass::Inside);
        assert_eq!(caster.classify(Vec3::splat(5.0)), PointClass::Outside);
        let d = caster.distance(Vec3::new(2.2, 0.0, 0.0));
        assert!((d - 0.2).abs() < 0.02, "d={d}");
    }

    #[test]
    fn visibility_through_open_space() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let caster = RayCaster::build(&m, Tolerance::default()).unwrap();
        assert!(caster.is_visible(Vec3::new(0.0, 0.0, 3.0), Vec3::Z));
        assert!(!caster.is_visible(Vec3::new(0.0, 0.0, 3.0), -Vec3::Z));
    }

    #[test]
    fn all_hits_are_sorted() {
        let m = primitives::hollow_box(Vec3::new(10.0, 10.0, 10.0), 1.0).unwrap();
        let caster = RayCaster::build(&m, Tolerance::default()).unwrap();
        let hits = caster.all_hits(Vec3::new(0.3, 0.2, 20.0), -Vec3::Z);
        assert_eq!(hits.len(), 4);
        for w in hits.windows(2) {
            assert!(w[0].t <= w[1].t);
        }
    }
}
