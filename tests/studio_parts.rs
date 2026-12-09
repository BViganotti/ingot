//! Studio part library and API-level analysis checks.

use ingot::dfm::{analyze, DfmOptions};
use ingot::math::Vec3;
use ingot::studio::{part_mesh, parts};

#[test]
fn all_library_parts_build_and_are_watertight() {
    for p in parts() {
        let m = part_mesh(p.id).unwrap();
        assert!(!m.is_empty(), "{}", p.id);
        assert!(
            ingot::mesh::is_watertight_independent(&m),
            "{} failed watertight check",
            p.id
        );
    }
}

#[test]
fn library_parts_produce_deterministic_dfm() {
    for id in ["plate_hole", "pocket_plate", "boss_plate", "rib_plate", "slot_plate", "tube"] {
        let m = part_mesh(id).unwrap();
        let a = analyze(&m, DfmOptions::default()).unwrap();
        let b = analyze(&m, DfmOptions::default()).unwrap();
        assert_eq!(a.to_json_string(), b.to_json_string(), "{id}");
        assert!(a.thickness.stats.valid > 0);
    }
}

#[test]
fn bracket_has_two_recognized_holes() {
    let m = part_mesh("bracket").unwrap();
    let r = analyze(
        &m,
        DfmOptions {
            min_draft_deg: 0.0,
            ..DfmOptions::default()
        },
    )
    .unwrap();
    let holes = r
        .features
        .features
        .iter()
        .filter(|f| f.kind == ingot::dfm::FeatureKind::Hole)
        .count();
    assert_eq!(holes, 2);
    assert!(r.thickness.stats.min >= 5.9);
    assert!(r.undercut.undercut_area > 0.0);
}

#[test]
fn unknown_part_is_a_typed_error() {
    let err = part_mesh("does-not-exist").unwrap_err();
    assert!(err.to_string().contains("unknown part"));
}

#[test]
fn all_parts_accept_a_horizontal_pull_without_panicking() {
    for p in parts() {
        let m = part_mesh(p.id).unwrap();
        let r = analyze(
            &m,
            DfmOptions {
                pull: Vec3::X,
                max_samples: 500,
                ..DfmOptions::default()
            },
        );
        assert!(r.is_ok(), "{}: {:?}", p.id, r.err());
    }
}
