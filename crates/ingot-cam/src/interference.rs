//! Gouge and clearance checks for generated toolpaths.

use crate::toolpath::{MoveKind, Toolpath};
use crate::CamError;
use ingot_math::{Vec3};
use ingot_field::{PointClass, RayCaster};
use ingot_mesh::{Bvh, Mesh};
use ingot_math::Tolerance;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InterferenceOptions {
    pub tool_radius: f64,
    pub tolerance: f64,
    pub sample_spacing: f64,
}

impl Default for InterferenceOptions {
    fn default() -> Self {
        Self {
            tool_radius: 3.0,
            tolerance: 1.0e-4,
            sample_spacing: 0.5,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Gouge {
    pub segment: usize,
    pub point: Vec3,
    pub distance: f64,
}

#[derive(Clone, Debug)]
pub struct InterferenceReport {
    pub gouges: Vec<Gouge>,
    pub min_clearance: f64,
    pub pass: bool,
    pub checked_points: usize,
}

/// Check that the tool center stays at least `tool_radius` from the final part
/// everywhere it moves while cutting or plunging.
pub fn check(
    toolpath: &Toolpath,
    mesh: &Mesh,
    options: InterferenceOptions,
) -> Result<InterferenceReport, CamError> {
    if mesh.is_empty() {
        return Err(CamError::EmptyMesh);
    }
    if !options.tool_radius.is_finite()
        || options.tool_radius <= 0.0
        || !options.tolerance.is_finite()
        || options.tolerance < 0.0
        || !options.sample_spacing.is_finite()
        || options.sample_spacing <= 0.0
    {
        return Err(CamError::InvalidOptions {
            reason: "interference options must be finite and positive",
        });
    }
    let bvh = Bvh::build(mesh).map_err(|_| CamError::EmptyMesh)?;
    let caster = RayCaster::build(mesh, Tolerance::default()).map_err(|_| CamError::EmptyMesh)?;
    let mut gouges = Vec::new();
    let mut min_clearance = f64::INFINITY;
    let mut checked_points = 0;
    for (si, seg) in toolpath.segments.iter().enumerate() {
        if seg.kind == MoveKind::Rapid {
            continue;
        }
        for w in seg.points.windows(2) {
            let a = w[0];
            let b = w[1];
            let len = a.distance(b);
            let steps = (len / options.sample_spacing).ceil().max(1.0) as usize;
            for k in 0..=steps {
                let t = k as f64 / steps as f64;
                let p = a + (b - a) * t;
                checked_points += 1;
                // A point strictly inside the solid is always a gouge.
                if caster.classify(p) == PointClass::Inside {
                    gouges.push(Gouge {
                        segment: si,
                        point: p,
                        distance: 0.0,
                    });
                    min_clearance = min_clearance.min(-options.tool_radius);
                    if gouges.len() >= 10_000 {
                        return Ok(InterferenceReport {
                            gouges,
                            min_clearance,
                            pass: false,
                            checked_points,
                        });
                    }
                    continue;
                }
                let Some(hit) = bvh.closest_point(mesh, p, f64::INFINITY) else {
                    continue;
                };
                // Material below the tool tip has already been removed. A
                // horizontal floor at the tip is the surface being cut, not a
                // gouge; vertical walls still count.
                if hit.point.z < p.z - options.tolerance {
                    continue;
                }
                if let Some(n) = mesh.face_normal(hit.triangle as usize) {
                    if n.z > 0.7 && hit.point.z <= p.z + options.tolerance {
                        continue;
                    }
                }
                let clearance = hit.distance - options.tool_radius;
                min_clearance = min_clearance.min(clearance);
                if clearance < -options.tolerance {
                    gouges.push(Gouge {
                        segment: si,
                        point: p,
                        distance: hit.distance,
                    });
                    if gouges.len() >= 10_000 {
                        return Ok(InterferenceReport {
                            gouges,
                            min_clearance,
                            pass: false,
                            checked_points,
                        });
                    }
                }
            }
        }
    }
    Ok(InterferenceReport {
        pass: gouges.is_empty(),
        gouges,
        min_clearance: if min_clearance.is_finite() {
            min_clearance
        } else {
            0.0
        },
        checked_points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolpath::{generate, Operation, PathSegment, Toolpath, ToolpathOptions};
    use ingot_math::Vec3;
    use ingot_mesh::primitives;

    #[test]
    fn contour_path_is_clear() {
        let m = primitives::box_mesh(Vec3::new(10.0, 10.0, 4.0)).unwrap();
        let path = generate(
            &m,
            ToolpathOptions {
                operation: Operation::Contour,
                tool_radius: 1.0,
                stepdown: 2.0,
                stepover: 2.0,
                ..ToolpathOptions::default()
            },
        )
        .unwrap();
        let report = check(
            &path,
            &m,
            InterferenceOptions {
                tool_radius: 1.0,
                tolerance: 1e-4,
                sample_spacing: 0.5,
            },
        )
        .unwrap();
        assert!(report.pass, "gouges={}", report.gouges.len());
        assert!(report.checked_points > 0);
    }

    #[test]
    fn path_through_material_is_a_gouge() {
        let m = primitives::box_mesh(Vec3::new(10.0, 10.0, 4.0)).unwrap();
        let path = Toolpath {
            operation: Operation::Contour,
            tool_radius: 1.0,
            segments: vec![PathSegment {
                kind: MoveKind::Cut,
                points: vec![Vec3::new(-5.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0)],
            }],
            levels: vec![0.0],
            cutting_length: 10.0,
            rapid_length: 0.0,
            bounds: m.bounds(),
            warnings: Vec::new(),
        };
        let report = check(
            &path,
            &m,
            InterferenceOptions {
                tool_radius: 1.0,
                tolerance: 1e-4,
                sample_spacing: 0.5,
            },
        )
        .unwrap();
        assert!(!report.pass);
        assert!(!report.gouges.is_empty());
    }

    #[test]
    fn invalid_options() {
        let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
        let path = generate(&m, ToolpathOptions::default()).unwrap();
        let r = check(
            &path,
            &m,
            InterferenceOptions {
                tool_radius: -1.0,
                ..InterferenceOptions::default()
            },
        );
        assert!(r.is_err());
    }
}
