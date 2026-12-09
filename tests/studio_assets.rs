//! Embedded Studio asset contract.

use ingot::studio::assets;

#[test]
fn index_is_self_contained_and_exposes_controls() {
    let html = assets::INDEX_HTML;
    assert!(html.contains("<canvas id=\"gl\""));
    assert!(html.contains("src=\"/app.js\""));
    assert!(html.contains("href=\"/style.css\""));
    assert!(html.contains("partSelect"));
    assert!(html.contains("heatmapToggle"));
    assert!(html.contains("clipSlider"));
    assert!(html.contains("passBadge"));
    assert!(html.contains("camBtn"));
    assert!(!html.contains("cdn"));
    assert!(!html.contains("fonts.googleapis"));
}

#[test]
fn javascript_uses_the_local_api_and_raw_webgl() {
    let js = assets::APP_JS;
    assert!(js.contains("getContext('webgl'"));
    assert!(js.contains("/api/analyze"));
    assert!(js.contains("/api/cam"));
    assert!(js.contains("/api/parts"));
    assert!(js.contains("location.search"));
    assert!(!js.contains("three"));
    assert!(!js.contains("fetch('http"));
    assert!(js.len() > 10_000);
}

#[test]
fn stylesheet_is_original_and_local() {
    let css = assets::STYLE_CSS;
    assert!(css.contains(":root"));
    assert!(css.contains(".layout"));
    assert!(css.contains(".legend-bar"));
    assert!(!css.contains("@import"));
    assert!(!css.contains("url(http"));
}
