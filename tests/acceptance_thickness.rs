//! Acceptance: wall thickness within 0.01 mm on analytic reference parts.

use ingot::field::{analyze, ThicknessError, ThicknessOptions};
use ingot::math::Vec3;
use ingot::mesh::{primitives, Mesh};

fn run(mesh: &Mesh) -> ingot::field::ThicknessResult {
    analyze(
        mesh,
        ThicknessOptions {
            max_samples: 5000,
            ..ThicknessOptions::default()
        },
    )
    .expect("analytic part must analyze")
}

#[test]
fn fifty_analytic_parts_match_known_wall_thickness() {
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
                parts.push((primitives::tube(r, r - t, h, 96).unwrap(), t, "tube"));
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
    assert!(parts.len() >= 50, "corpus has {} parts", parts.len());
    for (i, (mesh, expected, label)) in parts.iter().enumerate() {
        let result = run(mesh);
        let measured = result.stats.min;
        assert!(
            (measured - expected).abs() <= 0.01,
            "part {i} ({label}) expected {expected} mm, measured {measured} mm"
        );
        assert!(result.stats.tolerance > 0.0);
        assert!(result.stats.valid > 0);
    }
}

#[test]
fn thickness_refuses_open_and_non_manifold_inputs() {
    let mut open = Mesh::new();
    open.add_vertex(Vec3::ZERO).unwrap();
    open.add_vertex(Vec3::X).unwrap();
    open.add_vertex(Vec3::Y).unwrap();
    open.add_triangle(0, 1, 2).unwrap();
    let err = analyze(&open, ThicknessOptions::default()).unwrap_err();
    assert_eq!(err, ThicknessError::NotWatertight);

    let m = primitives::box_mesh(Vec3::splat(4.0)).unwrap();
    let bad = ThicknessOptions {
        max_samples: 0,
        ..ThicknessOptions::default()
    };
    assert!(analyze(&m, bad).is_err());
}

#[test]
fn heatmap_is_bounded_and_finite_where_measured() {
    let m = primitives::hollow_box(Vec3::new(20.0, 20.0, 20.0), 2.0).unwrap();
    let r = run(&m);
    let heat = ingot::field::vertex_heatmap(&m, &r);
    assert_eq!(heat.len(), m.vertex_count());
    for v in heat {
        if v.is_finite() {
            assert!(v > 0.0);
            assert!(v < 100.0);
        }
    }
    assert!(r.stats.median >= r.stats.min);
    assert!(r.stats.max >= r.stats.median);
}
