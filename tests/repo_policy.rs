//! Repository policy checks required by the project definition.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|_| panic!("missing {}", path.display()))
}

#[test]
fn no_external_crates_or_banned_libraries_are_declared() {
    let root = root();
    let mut manifests = vec![root.join("Cargo.toml")];
    for name in [
        "ingot-math",
        "ingot-mesh",
        "ingot-field",
        "ingot-bool",
        "ingot-dfm",
        "ingot-model",
        "ingot-cam",
        "ingot-json",
        "ingot-studio",
    ] {
        manifests.push(root.join("crates").join(name).join("Cargo.toml"));
    }
    manifests.push(root.join("bench").join("Cargo.toml"));
    manifests.push(root.join("fuzz").join("Cargo.toml"));
    for path in manifests {
        let text = read(&path).to_ascii_lowercase();
        for banned in ["cadquery", "opencascade", "occt", "trimesh", "three.js", "threejs"] {
            assert!(!text.contains(banned), "{} mentions {banned}", path.display());
        }
        for line in text.lines() {
            let line = line.trim();
            if line.contains(" = {") && !line.contains("workers = true") {
                assert!(
                    line.contains("path =") || line.starts_with("[lints]"),
                    "{} has a non-path dependency: {line}",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn no_ci_or_agent_workflow_files_are_present() {
    let root = root();
    assert!(!root.join(".github").join("workflows").exists());
    assert!(!root.join("AGENTS.md").exists());
    assert!(!root.join(".claude").exists());
    assert!(!root.join("skills").exists());
}

#[test]
fn license_is_mit() {
    let text = read(&root().join("LICENSE"));
    assert!(text.contains("MIT License"));
    assert!(text.contains("WITHOUT WARRANTY"));
}

#[test]
fn studio_assets_have_no_external_network_references() {
    let root = root();
    for asset in [
        root.join("crates/ingot-studio/assets/index.html"),
        root.join("crates/ingot-studio/assets/app.js"),
        root.join("crates/ingot-studio/assets/style.css"),
    ] {
        let text = read(&asset).to_ascii_lowercase();
        assert!(!text.contains("https://"), "{} has an external URL", asset.display());
        assert!(!text.contains("http://"), "{} has an external URL", asset.display());
        assert!(!text.contains("cdn."), "{} has a CDN reference", asset.display());
        assert!(!text.contains("@import"), "{} imports an external stylesheet", asset.display());
    }
}

#[test]
fn unsafe_code_is_not_used_in_the_workspace() {
    fn walk(dir: &Path, hits: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, hits);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                if path.ends_with("repo_policy.rs") {
                    continue;
                }
                let text = read(&path);
                if text.contains("unsafe ") || text.contains("unsafe{") {
                    hits.push(path);
                }
            }
        }
    }
    let mut hits = Vec::new();
    walk(&root().join("src"), &mut hits);
    walk(&root().join("crates"), &mut hits);
    walk(&root().join("tests"), &mut hits);
    assert!(hits.is_empty(), "unsafe code in {hits:?}");
}

#[test]
fn required_deliverables_exist() {
    let root = root();
    for rel in [
        "README.md",
        "LICENSE",
        "CHANGELOG.md",
        "LIMITATIONS.md",
        "FINAL_REPORT.md",
        "docs/architecture.md",
        "docs/numerics.md",
        "docs/formats.md",
        "examples/parts/bracket.stl",
        "tests/malformed.rs",
        "fuzz/src/main.rs",
        "bench/src/main.rs",
        "e2e/studio.spec.js",
    ] {
        assert!(root.join(rel).exists(), "missing {rel}");
    }
}
