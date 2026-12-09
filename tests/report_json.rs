//! DFM JSON report schema and determinism.

use ingot::dfm::{analyze, DfmOptions, FeatureKind};
use ingot::json::{parse, Value};
use ingot::math::Vec3;
use ingot::mesh::primitives;

fn report_json() -> Value {
    let m = primitives::plate_with_rect_pocket(30.0, 24.0, 8.0, 14.0, 10.0, 3.0, 96).unwrap();
    let r = analyze(
        &m,
        DfmOptions {
            pull: Vec3::Z,
            min_wall_thickness: 1.0,
            min_draft_deg: 1.0,
            ..DfmOptions::default()
        },
    )
    .unwrap();
    let text = r.to_json_string();
    parse(&text).unwrap()
}

#[test]
fn schema_fields_and_lengths() {
    let v = report_json();
    assert_eq!(v.get("schema").unwrap().as_str(), Some("ingot.dfm.v1"));
    assert!(v.get("pass").unwrap().as_bool().is_some());
    assert_eq!(v.get("pull").unwrap().as_array().unwrap().len(), 3);
    let summary = v.get("summary").unwrap();
    for key in [
        "min_wall",
        "min_draft_deg",
        "undercut_area",
        "min_feature_size",
        "feature_count",
    ] {
        assert!(summary.get(key).unwrap().as_f64().is_some(), "{key}");
    }
    let thickness = v.get("thickness").unwrap();
    let faces = thickness.get("face_thickness").unwrap().as_array().unwrap();
    assert_eq!(faces.len(), 768);
    let draft = v.get("draft").unwrap();
    assert_eq!(
        draft.get("face_angles_deg").unwrap().as_array().unwrap().len(),
        768
    );
    assert_eq!(
        v.get("undercut").unwrap().get("face_flags").unwrap().as_array().unwrap().len(),
        768
    );
    assert_eq!(
        v.get("reach").unwrap().get("face_flags").unwrap().as_array().unwrap().len(),
        768
    );
}

#[test]
fn features_have_expected_shape() {
    let v = report_json();
    let features = v.get("features").unwrap().as_array().unwrap();
    assert!(!features.is_empty());
    for f in features {
        let kind = f.get("kind").unwrap().as_str().unwrap();
        assert!(FeatureKind::all().iter().any(|k| k.as_str() == kind));
        assert_eq!(f.get("position").unwrap().as_array().unwrap().len(), 3);
        assert_eq!(f.get("axis").unwrap().as_array().unwrap().len(), 3);
        assert!(f.get("diameter").unwrap().as_f64().is_some());
        assert!(!f.get("faces").unwrap().as_array().unwrap().is_empty());
    }
}

#[test]
fn issues_are_typed_and_have_limits() {
    let m = primitives::box_mesh(Vec3::new(20.0, 20.0, 4.0)).unwrap();
    let r = analyze(&m, DfmOptions::default()).unwrap();
    let v = parse(&r.to_json_string()).unwrap();
    let issues = v.get("issues").unwrap().as_array().unwrap();
    assert!(!issues.is_empty());
    for issue in issues {
        assert!(matches!(
            issue.get("kind").unwrap().as_str().unwrap(),
            "thin_wall" | "low_draft" | "undercut" | "unreachable" | "small_feature"
        ));
        assert!(matches!(
            issue.get("severity").unwrap().as_str().unwrap(),
            "error" | "warning"
        ));
        assert!(issue.get("value").unwrap().as_f64().is_some());
        assert!(issue.get("limit").unwrap().as_f64().is_some());
    }
}

#[test]
fn report_is_deterministic() {
    let a = report_json();
    let b = report_json();
    assert_eq!(a, b);
    assert_eq!(a.to_string(), b.to_string());
}
