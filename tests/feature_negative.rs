//! Feature-rule negatives and boundaries.

use ingot::dfm::{recognize, FeatureKind, FeatureOptions};
use ingot::math::Vec3;
use ingot::mesh::{primitives, Mesh};

fn kinds(mesh: &Mesh) -> Vec<FeatureKind> {
    recognize(mesh, FeatureOptions::default())
        .unwrap()
        .features
        .iter()
        .map(|f| f.kind)
        .collect()
}

#[test]
fn plain_solids_have_no_features() {
    assert!(kinds(&primitives::box_mesh(Vec3::new(40.0, 30.0, 10.0)).unwrap()).is_empty());
    assert!(kinds(&primitives::sphere(10.0, 24, 32).unwrap()).is_empty());
    assert!(kinds(&primitives::cylinder(8.0, 20.0, 64).unwrap()).is_empty());
    assert!(kinds(&primitives::torus(10.0, 2.0, 48, 24).unwrap()).is_empty());
}

#[test]
fn tube_inner_wall_is_a_hole() {
    let m = primitives::tube(10.0, 8.0, 20.0, 96).unwrap();
    let k = kinds(&m);
    assert!(k.contains(&FeatureKind::Hole), "{k:?}");
}

#[test]
fn pocket_and_slot_split_on_aspect_ratio() {
    let pocket = primitives::plate_with_rect_pocket(30.0, 24.0, 8.0, 8.0, 7.0, 3.0, 64).unwrap();
    assert_eq!(kinds(&pocket), vec![FeatureKind::Pocket]);
    let slot = primitives::plate_with_rect_pocket(40.0, 24.0, 8.0, 24.0, 5.0, 3.0, 64).unwrap();
    assert_eq!(kinds(&slot), vec![FeatureKind::Slot]);
}

#[test]
fn boss_and_rib_split_on_aspect_ratio() {
    let boss = primitives::plate_with_boss(30.0, 30.0, 5.0, 5.0, 7.0, 64).unwrap();
    assert_eq!(kinds(&boss), vec![FeatureKind::Boss]);
    let rib = primitives::plate_with_rib(60.0, 30.0, 5.0, 4.0, 40.0, 7.0, 64).unwrap();
    assert_eq!(kinds(&rib), vec![FeatureKind::Rib]);
}

#[test]
fn feature_options_validate_and_scale() {
    let m = primitives::plate_with_circular_hole(20.0, 20.0, 4.0, 3.0, 64).unwrap();
    assert!(recognize(&m, FeatureOptions { min_diameter: 10.0, ..FeatureOptions::default() })
        .unwrap()
        .features
        .is_empty());
    assert!(recognize(&m, FeatureOptions { pull: Vec3::ZERO, ..FeatureOptions::default() }).is_err());
    assert!(recognize(
        &m,
        FeatureOptions {
            normal_group_deg: 0.0,
            ..FeatureOptions::default()
        }
    )
    .is_err());
}

#[test]
fn features_have_positive_dimensions_and_confidence() {
    let m = primitives::plate_with_boss(30.0, 30.0, 5.0, 5.0, 7.0, 64).unwrap();
    let report = recognize(&m, FeatureOptions::default()).unwrap();
    for f in report.features {
        assert!(f.area > 0.0);
        assert!(f.diameter > 0.0);
        assert!(f.length > 0.0);
        assert!(f.width > 0.0);
        assert!(f.confidence >= 0.0 && f.confidence <= 1.0);
        assert!(!f.faces.is_empty());
    }
}
