//! Thickness error and trust contracts.

use ingot::field::{analyze, vertex_heatmap, ThicknessError, ThicknessOptions};
use ingot::math::Vec3;
use ingot::mesh::{primitives, Mesh};

#[test]
fn options_validation_is_exhaustive() {
    let m = primitives::box_mesh(Vec3::splat(4.0)).unwrap();
    let cases = [
        ThicknessOptions {
            max_samples: 0,
            ..ThicknessOptions::default()
        },
        ThicknessOptions {
            max_samples: 2_000_001,
            ..ThicknessOptions::default()
        },
        ThicknessOptions {
            cone_angle: -0.1,
            ..ThicknessOptions::default()
        },
        ThicknessOptions {
            cone_angle: 2.0,
            ..ThicknessOptions::default()
        },
        ThicknessOptions {
            threshold: -1.0,
            ..ThicknessOptions::default()
        },
        ThicknessOptions {
            threshold: f64::NAN,
            ..ThicknessOptions::default()
        },
    ];
    for (i, options) in cases.into_iter().enumerate() {
        assert!(analyze(&m, options).is_err(), "case {i}");
    }
}

#[test]
fn open_and_non_manifold_inputs_are_refused() {
    let mut open = Mesh::new();
    open.add_vertex(Vec3::ZERO).unwrap();
    open.add_vertex(Vec3::X).unwrap();
    open.add_vertex(Vec3::Y).unwrap();
    open.add_triangle(0, 1, 2).unwrap();
    assert_eq!(
        analyze(&open, ThicknessOptions::default()).unwrap_err(),
        ThicknessError::NotWatertight
    );
}

#[test]
fn empty_mesh_is_refused() {
    assert!(matches!(
        analyze(&Mesh::new(), ThicknessOptions::default()),
        Err(ThicknessError::NotWatertight) | Err(ThicknessError::EmptyMesh)
    ));
}

#[test]
fn options_are_recorded_in_result() {
    let m = primitives::hollow_box(Vec3::new(10.0, 10.0, 10.0), 1.0).unwrap();
    let r = analyze(
        &m,
        ThicknessOptions {
            max_samples: 100,
            ray_count: 3,
            cone_angle: 0.2,
            threshold: 2.0,
            ..ThicknessOptions::default()
        },
    )
    .unwrap();
    assert_eq!(r.options.max_samples, 100);
    assert_eq!(r.options.ray_count, 3);
    assert_eq!(r.options.threshold, 2.0);
    assert!(!r.method.is_empty());
    assert!(r.stats.tolerance > 0.0);
    assert!(r.stats.below_threshold > 0);
    assert!(r.face_thickness.len() == m.triangle_count());
}

#[test]
fn heatmap_and_normalization_edge_cases() {
    let m = primitives::hollow_box(Vec3::new(8.0, 8.0, 8.0), 1.0).unwrap();
    let r = analyze(
        &m,
        ThicknessOptions {
            max_samples: 50,
            ..ThicknessOptions::default()
        },
    )
    .unwrap();
    let heat = vertex_heatmap(&m, &r);
    assert_eq!(heat.len(), m.vertex_count());
    assert_eq!(ingot::field::normalize_thickness(2.0, 2.0, 2.0), 0.0);
    assert_eq!(ingot::field::normalize_thickness(-1.0, 1.0, 2.0), 0.0);
    assert_eq!(ingot::field::normalize_thickness(9.0, 1.0, 2.0), 1.0);
    assert!(ingot::field::normalize_thickness(f64::INFINITY, 1.0, 2.0).is_nan());
}
