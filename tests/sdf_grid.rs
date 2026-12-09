//! Signed distance field integration checks.

use ingot::field::{
    gradient, sample, sample_grid, signed_distance, GridError, GridOptions, PointClass, RayCaster,
    SdfGrid,
};
use ingot::math::{Tolerance, Vec3};
use ingot::mesh::primitives;

#[test]
fn box_sdf_is_analytic() {
    let m = primitives::box_mesh(Vec3::new(2.0, 4.0, 6.0)).unwrap();
    let c = RayCaster::build(&m, Tolerance::default()).unwrap();
    assert!((signed_distance(&c, Vec3::ZERO) + 1.0).abs() < 1e-12);
    assert!((signed_distance(&c, Vec3::new(3.0, 0.0, 0.0)) - 2.0).abs() < 1e-12);
    assert!((signed_distance(&c, Vec3::new(0.0, 5.0, 0.0)) - 3.0).abs() < 1e-12);
    let s = sample(&c, Vec3::new(3.0, 0.0, 0.0));
    assert_eq!(s.class, PointClass::Outside);
    assert!((s.distance - 2.0).abs() < 1e-12);
    assert!(s.normal.is_some());
}

#[test]
fn sphere_sdf_matches_analytic_within_tessellation_error() {
    let m = primitives::sphere(5.0, 48, 64).unwrap();
    let c = RayCaster::build(&m, Tolerance::default()).unwrap();
    for r in [0.0, 2.0, 4.5, 5.0, 5.05, 8.0] {
        let d = signed_distance(&c, Vec3::new(r, 0.0, 0.0));
        assert!((d - (r - 5.0)).abs() < 0.05, "r={r} d={d}");
    }
}

#[test]
fn grid_signs_crossings_and_limits() {
    let m = primitives::sphere(3.0, 20, 28).unwrap();
    let c = RayCaster::build(&m, Tolerance::default()).unwrap();
    let grid = sample_grid(
        &c,
        GridOptions {
            nx: 16,
            ny: 16,
            nz: 16,
            max_cells: 4096,
            padding: 0.5,
        },
    )
    .unwrap();
    assert_eq!(grid.values.len(), 4096);
    assert!(grid.min_value() < 0.0);
    assert!(grid.max_value() > 0.0);
    assert!(grid.crossing_cells() > 0);
    let center = grid.index(8, 8, 8);
    assert!(grid.values[center] < 0.0);
    let corner = grid.index(0, 0, 0);
    assert!(grid.values[corner] > 0.0);
    let p = grid.point(1, 2, 3);
    assert!(p.is_finite());
    assert!(matches!(
        sample_grid(
            &c,
            GridOptions {
                nx: 1000,
                ny: 1000,
                nz: 1000,
                max_cells: 10,
                padding: 0.0
            }
        ),
        Err(GridError::TooManyCells { .. })
    ));
}

#[test]
fn gradient_points_outward() {
    let m = primitives::sphere(4.0, 32, 48).unwrap();
    let c = RayCaster::build(&m, Tolerance::default()).unwrap();
    let p = Vec3::new(6.0, 0.0, 0.0);
    let g = gradient(&m, &c.bvh, p, 1e-3);
    assert!(g.length() > 0.1);
    assert!(g.normalize_or_zero().dot(Vec3::X) > 0.8);
}

#[test]
fn grid_rejects_invalid_resolution_and_empty_mesh() {
    let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
    let c = RayCaster::build(&m, Tolerance::default()).unwrap();
    assert!(matches!(
        sample_grid(
            &c,
            GridOptions {
                nx: 0,
                ..GridOptions::default()
            }
        ),
        Err(GridError::InvalidResolution)
    ));
    let empty = SdfGrid {
        bounds: ingot::math::Bounds3::empty(),
        nx: 0,
        ny: 0,
        nz: 0,
        spacing: Vec3::ZERO,
        values: Vec::new(),
    };
    assert_eq!(empty.crossing_cells(), 0);
}
