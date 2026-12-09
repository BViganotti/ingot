//! Deterministic feature-tree rebuild.

use crate::feature::{FeatureOp, FeatureTree};
use crate::ModelError;
use ingot_bool::{boolean, BooleanOp, BooleanOptions};
use ingot_mesh::Mesh;

#[derive(Clone, Debug)]
pub struct StepResult {
    pub index: usize,
    pub name: String,
    pub op: FeatureOp,
    pub triangles: usize,
    pub volume: f64,
}

#[derive(Clone, Debug)]
pub struct RebuildResult {
    pub mesh: Mesh,
    pub steps: Vec<StepResult>,
    pub warnings: Vec<String>,
}

/// Rebuild every enabled feature in order.
pub fn rebuild(tree: &FeatureTree) -> Result<RebuildResult, ModelError> {
    let enabled: Vec<(usize, &crate::feature::Feature)> = tree
        .features
        .iter()
        .enumerate()
        .filter(|(_, f)| f.enabled)
        .collect();
    if enabled.is_empty() {
        return Err(ModelError::NoFeatures);
    }
    if enabled[0].1.op != FeatureOp::Base {
        return Err(ModelError::NoBase);
    }
    let mut warnings = Vec::new();
    let mut steps = Vec::new();
    let mut current: Option<Mesh> = None;

    for (index, feature) in enabled {
        let shape = feature.shape.build()?;
        let mesh = match (feature.op, current.take()) {
            (FeatureOp::Base, None) => shape,
            (FeatureOp::Base, Some(_)) => {
                return Err(ModelError::InvalidParameter {
                    reason: "only the first enabled feature can be the base",
                })
            }
            (op, None) => {
                let _ = op;
                return Err(ModelError::NoBase);
            }
            (FeatureOp::Add, Some(base)) => {
                boolean(&base, &shape, BooleanOp::Union, BooleanOptions::default())?.mesh
            }
            (FeatureOp::Subtract, Some(base)) => {
                boolean(&base, &shape, BooleanOp::Subtract, BooleanOptions::default())?.mesh
            }
            (FeatureOp::Intersect, Some(base)) => {
                boolean(&base, &shape, BooleanOp::Intersect, BooleanOptions::default())?.mesh
            }
        };
        steps.push(StepResult {
            index,
            name: feature.name.clone(),
            op: feature.op,
            triangles: mesh.triangle_count(),
            volume: mesh.volume(),
        });
        current = Some(mesh);
    }

    let mesh = current.ok_or(ModelError::NoFeatures)?;
    if !ingot_mesh::is_watertight_independent(&mesh) {
        warnings.push("rebuild result is not watertight".to_string());
    }
    Ok(RebuildResult {
        mesh,
        steps,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature::{plate_with_hole_mesh, Feature, FeatureOp, FeatureTree, ShapeKind};
    use crate::sketch::Sketch;
    use ingot_math::{Frame, Vec2, Vec3};
    use ingot_mesh::primitives;

    #[test]
    fn plate_with_hole_rebuilds() {
        let tree = FeatureTree::plate_with_hole(Vec2::new(20.0, 20.0), 4.0, 3.0).unwrap();
        let r = tree.rebuild().unwrap();
        let expected = 20.0 * 20.0 * 4.0 - std::f64::consts::PI * 9.0 * 4.0;
        assert!((r.mesh.volume() / expected - 1.0).abs() < 5e-3);
        assert!(r.warnings.is_empty());
        assert_eq!(r.steps.len(), 2);
        assert!(ingot_mesh::is_watertight_independent(&r.mesh));
        assert!((plate_with_hole_mesh(20.0, 20.0, 4.0, 3.0).unwrap().volume() / expected - 1.0).abs() < 5e-3);
    }

    #[test]
    fn rebuild_is_deterministic_and_parametric() {
        let mut tree = FeatureTree::plate_with_hole(Vec2::new(20.0, 20.0), 4.0, 3.0).unwrap();
        let a = tree.rebuild().unwrap();
        let b = tree.rebuild().unwrap();
        assert_eq!(a.mesh.triangle_count(), b.mesh.triangle_count());
        assert_eq!(a.mesh.volume(), b.mesh.volume());
        // Change the hole radius parameter and rebuild.
        if let ShapeKind::Extrude { sketch, .. } = &mut tree.features[1].shape {
            sketch.circles[0].radius = 5.0;
        }
        let c = tree.rebuild().unwrap();
        assert!(c.mesh.volume() < a.mesh.volume());
    }

    #[test]
    fn union_and_intersect_features() {
        let base = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 10.0, 10.0).unwrap();
        let other = Sketch::rectangle(Frame::WORLD_XY, Vec2::new(4.0, 0.0), 10.0, 4.0).unwrap();
        let mut tree = FeatureTree::new();
        tree.push(Feature::new(
            "base",
            FeatureOp::Base,
            ShapeKind::extrude(base, 2.0),
        ));
        tree.push(Feature::new(
            "add",
            FeatureOp::Add,
            ShapeKind::extrude(other, 2.0),
        ));
        let r = tree.rebuild().unwrap();
        assert!(r.mesh.volume() > 200.0);
        assert!(ingot_mesh::is_watertight_independent(&r.mesh));
    }

    #[test]
    fn missing_base_is_an_error() {
        let mut tree = FeatureTree::new();
        let s = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 2.0, 2.0).unwrap();
        tree.push(Feature::new(
            "subtract first",
            FeatureOp::Subtract,
            ShapeKind::extrude(s, 2.0),
        ));
        assert_eq!(tree.rebuild().unwrap_err(), ModelError::NoBase);

        let mut empty = FeatureTree::new();
        assert_eq!(empty.rebuild().unwrap_err(), ModelError::NoFeatures);
        let s = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 2.0, 2.0).unwrap();
        empty.push(Feature::new("base", FeatureOp::Base, ShapeKind::extrude(s, 2.0)));
        empty.features[0].enabled = false;
        assert_eq!(empty.rebuild().unwrap_err(), ModelError::NoFeatures);
    }

    #[test]
    fn direct_shape_matches_primitives() {
        let s = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 4.0, 6.0).unwrap();
        let m = ShapeKind::extrude(s, 3.0).build().unwrap();
        let b = primitives::box_mesh(Vec3::new(4.0, 6.0, 3.0)).unwrap();
        assert!((m.volume() - b.volume()).abs() < 1e-9);
    }
}
