//! Signed distance queries and gridded sampling for closed meshes.
//!
//! The sign is negative inside and positive outside. Distance is the exact
//! Euclidean distance to the nearest triangle, obtained from the mesh BVH.

use crate::raycast::{PointClass, RayCaster};
use ingot_math::{Bounds3, Vec3};

/// A single signed distance sample.
#[derive(Clone, Copy, Debug)]
pub struct SdfSample {
    pub point: Vec3,
    pub distance: f64,
    pub class: PointClass,
    /// Outward unit normal at the closest surface point, if available.
    pub normal: Option<Vec3>,
}

/// Signed distance to the surface. Negative inside, positive outside.
pub fn signed_distance(caster: &RayCaster<'_>, p: Vec3) -> f64 {
    let Some((_, tri, distance)) = caster.closest(p) else {
        return f64::INFINITY;
    };
    let class = caster.classify(p);
    match class {
        PointClass::Inside => -distance,
        PointClass::Outside => distance,
        PointClass::Boundary => {
            let _ = tri;
            0.0
        }
    }
}

/// Signed distance with a normal at the closest surface point.
pub fn sample(caster: &RayCaster<'_>, p: Vec3) -> SdfSample {
    let class = caster.classify(p);
    let (distance, normal) = match caster.closest(p) {
        Some((_, tri, distance)) => {
            let normal = caster.mesh.face_normal(tri as usize);
            let signed = match class {
                PointClass::Inside => -distance,
                PointClass::Outside => distance,
                PointClass::Boundary => 0.0,
            };
            (signed, normal)
        }
        None => (f64::INFINITY, None),
    };
    SdfSample {
        point: p,
        distance,
        class,
        normal,
    }
}

/// A regular Cartesian SDF grid.
#[derive(Clone, Debug)]
pub struct SdfGrid {
    pub bounds: Bounds3,
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    pub spacing: Vec3,
    /// Values in x-major, then y, then z order.
    pub values: Vec<f32>,
}

impl SdfGrid {
    pub fn index(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.ny + y) * self.nx + x
    }

    pub fn value(&self, x: usize, y: usize, z: usize) -> f32 {
        self.values[self.index(x, y, z)]
    }

    pub fn point(&self, x: usize, y: usize, z: usize) -> Vec3 {
        self.bounds.min
            + Vec3::new(
                x as f64 * self.spacing.x,
                y as f64 * self.spacing.y,
                z as f64 * self.spacing.z,
            )
    }

    pub fn min_value(&self) -> f32 {
        self.values.iter().copied().fold(f32::INFINITY, f32::min)
    }

    pub fn max_value(&self) -> f32 {
        self.values
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max)
    }

    /// Count cells whose corners bracket the zero level.
    pub fn crossing_cells(&self) -> usize {
        let mut count = 0;
        for z in 0..self.nz.saturating_sub(1) {
            for y in 0..self.ny.saturating_sub(1) {
                for x in 0..self.nx.saturating_sub(1) {
                    let mut neg = false;
                    let mut pos = false;
                    for dz in 0..2 {
                        for dy in 0..2 {
                            for dx in 0..2 {
                                let v = self.value(x + dx, y + dy, z + dz);
                                neg |= v < 0.0;
                                pos |= v > 0.0;
                            }
                        }
                    }
                    if neg && pos {
                        count += 1;
                    }
                }
            }
        }
        count
    }
}

/// Grid sampling options with a hard cell budget.
#[derive(Clone, Copy, Debug)]
pub struct GridOptions {
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    pub max_cells: usize,
    pub padding: f64,
}

impl Default for GridOptions {
    fn default() -> Self {
        Self {
            nx: 32,
            ny: 32,
            nz: 32,
            max_cells: 2_000_000,
            padding: 0.1,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum GridError {
    EmptyMesh,
    InvalidResolution,
    TooManyCells { requested: usize, limit: usize },
    NonFiniteBounds,
}

impl std::fmt::Display for GridError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GridError::EmptyMesh => write!(f, "cannot sample an empty mesh"),
            GridError::InvalidResolution => write!(f, "grid resolution must be at least 1"),
            GridError::TooManyCells { requested, limit } => {
                write!(f, "grid requests {requested} cells, limit is {limit}")
            }
            GridError::NonFiniteBounds => write!(f, "grid bounds are not finite"),
        }
    }
}

impl std::error::Error for GridError {}

/// Sample a signed distance grid over the mesh bounds plus padding.
pub fn sample_grid(caster: &RayCaster<'_>, opts: GridOptions) -> Result<SdfGrid, GridError> {
    if caster.mesh.is_empty() {
        return Err(GridError::EmptyMesh);
    }
    if opts.nx == 0 || opts.ny == 0 || opts.nz == 0 {
        return Err(GridError::InvalidResolution);
    }
    let cells = opts
        .nx
        .checked_mul(opts.ny)
        .and_then(|v| v.checked_mul(opts.nz))
        .ok_or(GridError::TooManyCells {
            requested: usize::MAX,
            limit: opts.max_cells,
        })?;
    if cells > opts.max_cells {
        return Err(GridError::TooManyCells {
            requested: cells,
            limit: opts.max_cells,
        });
    }
    let base = caster.mesh.bounds();
    if base.is_empty() || !base.min.is_finite() || !base.max.is_finite() {
        return Err(GridError::NonFiniteBounds);
    }
    let pad = opts.padding.max(0.0);
    let bounds = Bounds3 {
        min: base.min - Vec3::splat(pad),
        max: base.max + Vec3::splat(pad),
    };
    let size = bounds.size();
    let spacing = Vec3::new(
        if opts.nx > 1 { size.x / (opts.nx - 1) as f64 } else { 0.0 },
        if opts.ny > 1 { size.y / (opts.ny - 1) as f64 } else { 0.0 },
        if opts.nz > 1 { size.z / (opts.nz - 1) as f64 } else { 0.0 },
    );
    let mut values = Vec::with_capacity(cells);
    for z in 0..opts.nz {
        for y in 0..opts.ny {
            for x in 0..opts.nx {
                let p = bounds.min
                    + Vec3::new(
                        x as f64 * spacing.x,
                        y as f64 * spacing.y,
                        z as f64 * spacing.z,
                    );
                values.push(signed_distance(caster, p) as f32);
            }
        }
    }
    Ok(SdfGrid {
        bounds,
        nx: opts.nx,
        ny: opts.ny,
        nz: opts.nz,
        spacing,
        values,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_math::Tolerance;
    use ingot_mesh::primitives;

    #[test]
    fn exact_box_sdf() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let caster = RayCaster::build(&m, Tolerance::default()).unwrap();
        assert!((signed_distance(&caster, Vec3::ZERO) + 1.0).abs() < 1e-12);
        assert!((signed_distance(&caster, Vec3::new(3.0, 0.0, 0.0)) - 2.0).abs() < 1e-12);
        assert!((signed_distance(&caster, Vec3::new(1.0, 0.0, 0.0))).abs() < 1e-12);
        let s = sample(&caster, Vec3::new(3.0, 0.0, 0.0));
        assert_eq!(s.class, PointClass::Outside);
        assert!(s.normal.unwrap().dot(Vec3::X) > 0.99);
    }

    #[test]
    fn sphere_sdf_matches_analytic() {
        let m = primitives::sphere(2.0, 32, 48).unwrap();
        let caster = RayCaster::build(&m, Tolerance::default()).unwrap();
        for r in [0.0, 1.0, 1.8, 2.0, 2.02, 3.0] {
            let v = signed_distance(&caster, Vec3::new(r, 0.0, 0.0));
            let expected = r - 2.0;
            assert!((v - expected).abs() < 0.02, "r={r} v={v} expected={expected}");
        }
    }

    #[test]
    fn grid_has_expected_signs_and_crossings() {
        let m = primitives::sphere(2.0, 16, 24).unwrap();
        let caster = RayCaster::build(&m, Tolerance::default()).unwrap();
        let grid = sample_grid(
            &caster,
            GridOptions {
                nx: 20,
                ny: 20,
                nz: 20,
                max_cells: 10_000,
                padding: 0.5,
            },
        )
        .unwrap();
        assert_eq!(grid.values.len(), 8000);
        assert!(grid.min_value() < -1.0);
        assert!(grid.max_value() > 1.0);
        assert!(grid.crossing_cells() > 0);
        let center = grid.index(10, 10, 10);
        assert!(grid.values[center] < 0.0);
        let corner = grid.index(0, 0, 0);
        assert!(grid.values[corner] > 0.0);
    }

    #[test]
    fn grid_limits_are_enforced() {
        let m = primitives::box_mesh(Vec3::splat(1.0)).unwrap();
        let caster = RayCaster::build(&m, Tolerance::default()).unwrap();
        let err = sample_grid(
            &caster,
            GridOptions {
                nx: 1000,
                ny: 1000,
                nz: 1000,
                max_cells: 1000,
                padding: 0.0,
            },
        );
        assert!(matches!(err, Err(GridError::TooManyCells { .. })));
        assert!(matches!(
            sample_grid(
                &caster,
                GridOptions {
                    nx: 0,
                    ..GridOptions::default()
                }
            ),
            Err(GridError::InvalidResolution)
        ));
    }
}
