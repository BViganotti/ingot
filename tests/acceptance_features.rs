//! Acceptance: deterministic feature recognition precision/recall.

use ingot::dfm::{recognize, FeatureKind, FeatureOptions};
use ingot::math::Vec3;
use ingot::mesh::{primitives, Mesh};

#[test]
fn labeled_feature_corpus_reaches_precision_and_recall() {
    let mut corpus: Vec<(Mesh, Option<FeatureKind>)> = Vec::new();
    for (w, r) in [(20.0, 2.0), (30.0, 4.0), (25.0, 3.0), (40.0, 5.0)] {
        corpus.push((
            primitives::plate_with_circular_hole(w, w, 5.0, r, 64).unwrap(),
            Some(FeatureKind::Hole),
        ));
    }
    for (pw, pd) in [(8.0, 6.0), (10.0, 7.0), (6.0, 5.0), (9.0, 9.0)] {
        corpus.push((
            primitives::plate_with_rect_pocket(24.0, 24.0, 6.0, pw, pd, 2.0, 64).unwrap(),
            Some(FeatureKind::Pocket),
        ));
    }
    for (r, h) in [(2.0, 2.0), (3.0, 4.0), (2.5, 5.0), (4.0, 3.0)] {
        corpus.push((
            primitives::plate_with_boss(24.0, 24.0, 4.0, r, h, 64).unwrap(),
            Some(FeatureKind::Boss),
        ));
    }
    for (rl, rh) in [(16.0, 3.0), (20.0, 5.0), (12.0, 2.0), (18.0, 4.0)] {
        corpus.push((
            primitives::plate_with_rib(30.0, 24.0, 4.0, rh, rl, 4.0, 64).unwrap(),
            Some(FeatureKind::Rib),
        ));
    }
    for (sl, sw) in [(14.0, 3.0), (16.0, 4.0), (12.0, 2.5), (18.0, 4.5)] {
        corpus.push((
            primitives::plate_with_rect_pocket(24.0, 24.0, 6.0, sl, sw, 2.0, 64).unwrap(),
            Some(FeatureKind::Slot),
        ));
    }
    corpus.push((primitives::box_mesh(Vec3::new(20.0, 20.0, 10.0)).unwrap(), None));
    corpus.push((primitives::sphere(8.0, 24, 32).unwrap(), None));

    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut fneg = 0usize;
    for (i, (mesh, expected)) in corpus.iter().enumerate() {
        let report = recognize(mesh, FeatureOptions::default()).unwrap();
        match expected {
            Some(kind) => {
                if report.features.iter().any(|f| f.kind == *kind) {
                    tp += 1;
                } else {
                    fneg += 1;
                    eprintln!("part {i}: expected {kind:?}, got {:?}", report.features.iter().map(|f| f.kind).collect::<Vec<_>>());
                }
                fp += report.features.iter().filter(|f| f.kind != *kind).count();
            }
            None => fp += report.features.len(),
        }
    }
    let precision = tp as f64 / (tp + fp) as f64;
    let recall = tp as f64 / (tp + fneg) as f64;
    assert!(precision >= 0.95, "precision={precision} tp={tp} fp={fp}");
    assert!(recall >= 0.95, "recall={recall} tp={tp} fn={fneg}");
}
