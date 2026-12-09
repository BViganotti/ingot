//! Aggregated DFM analysis and JSON report generation.

use crate::draft::{self, DraftReport};
use crate::features::{self, FeatureKind, FeatureOptions, FeatureReport};
use crate::reach::{self, ReachReport};
use ingot_field::thickness::{self, ThicknessOptions, ThicknessResult};
use crate::undercut::{self, UndercutReport};
use crate::DfmError;
use ingot_json::Value;
use ingot_math::{Tolerance, Vec3};
use ingot_mesh::{is_watertight_independent, Mesh};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DfmOptions {
    pub pull: Vec3,
    pub min_draft_deg: f64,
    pub min_wall_thickness: f64,
    pub min_feature_size: f64,
    pub tool_radius: f64,
    pub max_samples: usize,
    pub tolerance: Tolerance,
}

impl Default for DfmOptions {
    fn default() -> Self {
        Self {
            pull: Vec3::Z,
            min_draft_deg: 1.0,
            min_wall_thickness: 1.0,
            min_feature_size: 0.5,
            tool_radius: 1.0,
            max_samples: 20_000,
            tolerance: Tolerance::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueKind {
    ThinWall,
    LowDraft,
    Undercut,
    Unreachable,
    SmallFeature,
}

#[derive(Clone, Debug)]
pub struct DfmIssue {
    pub kind: IssueKind,
    pub severity: &'static str,
    pub message: String,
    pub value: f64,
    pub limit: f64,
}

#[derive(Clone, Debug)]
pub struct DfmReport {
    pub thickness: ThicknessResult,
    pub draft: DraftReport,
    pub undercut: UndercutReport,
    pub reach: ReachReport,
    pub features: FeatureReport,
    pub min_feature_size: f64,
    pub features_summary: Vec<FeatureKind>,
    pub pass: bool,
    pub issues: Vec<DfmIssue>,
    pub options: DfmOptions,
}

impl DfmReport {
    pub fn to_json(&self) -> Value {
        let mut root = Value::object();
        root.set("schema", Value::str("ingot.dfm.v1"));
        root.set("pass", Value::Bool(self.pass));
        root.set("pull", vec3_json(self.options.pull));
        let mut options = Value::object();
        options.set("min_draft_deg", Value::num(self.options.min_draft_deg));
        options.set(
            "min_wall_thickness",
            Value::num(self.options.min_wall_thickness),
        );
        options.set(
            "min_feature_size",
            Value::num(self.options.min_feature_size),
        );
        options.set("tool_radius", Value::num(self.options.tool_radius));
        options.set("max_samples", Value::num(self.options.max_samples as f64));
        root.set("options", options);

        let mut summary = Value::object();
        summary.set("min_wall", Value::num(self.thickness.stats.min));
        summary.set("min_draft_deg", Value::num(self.draft.min_angle_deg));
        summary.set("undercut_area", Value::num(self.undercut.undercut_area));
        summary.set("min_feature_size", Value::num(self.min_feature_size));
        summary.set(
            "feature_count",
            Value::num(self.features.features.len() as f64),
        );
        root.set("summary", summary);

        let mut thickness = Value::object();
        thickness.set("min", Value::num(self.thickness.stats.min));
        thickness.set("max", Value::num(self.thickness.stats.max));
        thickness.set("mean", Value::num(self.thickness.stats.mean));
        thickness.set("median", Value::num(self.thickness.stats.median));
        thickness.set("p05", Value::num(self.thickness.stats.p05));
        thickness.set("p95", Value::num(self.thickness.stats.p95));
        thickness.set(
            "threshold",
            Value::num(self.thickness.stats.threshold),
        );
        thickness.set(
            "below_ratio",
            Value::num(self.thickness.stats.below_ratio),
        );
        thickness.set("valid", Value::num(self.thickness.stats.valid as f64));
        thickness.set(
            "samples",
            Value::num(self.thickness.stats.samples as f64),
        );
        thickness.set(
            "face_thickness",
            numbers(&self.thickness.face_thickness),
        );
        root.set("thickness", thickness);

        let mut draft = Value::object();
        draft.set("min_deg", Value::num(self.draft.min_angle_deg));
        draft.set("max_deg", Value::num(self.draft.max_angle_deg));
        draft.set("mean_deg", Value::num(self.draft.mean_angle_deg));
        draft.set(
            "offending_ratio",
            Value::num(self.draft.offending_ratio()),
        );
        draft.set(
            "offending_faces",
            u32s(&self.draft.offending_faces),
        );
        draft.set(
            "face_angles_deg",
            numbers(&self.draft.face_angles_deg),
        );
        root.set("draft", draft);

        let mut undercut = Value::object();
        undercut.set("ratio", Value::num(self.undercut.ratio()));
        undercut.set("area", Value::num(self.undercut.undercut_area));
        undercut.set(
            "faces",
            u32s(&self
                .undercut
                .faces
                .iter()
                .map(|f| f.face)
                .collect::<Vec<_>>()),
        );
        undercut.set(
            "face_flags",
            Value::Array(
                self.undercut
                    .face_flags
                    .iter()
                    .map(|&b| Value::Bool(b))
                    .collect(),
            ),
        );
        root.set("undercut", undercut);

        let mut reach = Value::object();
        reach.set("tool_radius", Value::num(self.reach.tool_radius));
        reach.set("blocked_ratio", Value::num(self.reach.blocked_ratio()));
        reach.set("blocked_area", Value::num(self.reach.blocked_area));
        reach.set("reachable_area", Value::num(self.reach.reachable_area));
        reach.set("blocked_faces", u32s(&self.reach.blocked_faces));
        reach.set(
            "face_flags",
            Value::Array(
                self.reach
                    .face_flags
                    .iter()
                    .map(|&b| Value::Bool(b))
                    .collect(),
            ),
        );
        root.set("reach", reach);

        let mut feature_values = Vec::with_capacity(self.features.features.len());
        for f in &self.features.features {
            let mut item = Value::object();
            item.set("kind", Value::str(f.kind.as_str()));
            item.set("position", vec3_json(f.position));
            item.set("axis", vec3_json(f.axis));
            item.set("diameter", Value::num(f.diameter));
            item.set("depth", Value::num(f.depth));
            item.set("height", Value::num(f.height));
            item.set("length", Value::num(f.length));
            item.set("width", Value::num(f.width));
            item.set("area", Value::num(f.area));
            item.set("confidence", Value::num(f.confidence));
            item.set("faces", u32s(&f.faces));
            feature_values.push(item);
        }
        root.set("features", Value::Array(feature_values));

        let mut issue_values = Vec::with_capacity(self.issues.len());
        for issue in &self.issues {
            let mut item = Value::object();
            item.set(
                "kind",
                Value::str(match issue.kind {
                    IssueKind::ThinWall => "thin_wall",
                    IssueKind::LowDraft => "low_draft",
                    IssueKind::Undercut => "undercut",
                    IssueKind::Unreachable => "unreachable",
                    IssueKind::SmallFeature => "small_feature",
                }),
            );
            item.set("severity", Value::str(issue.severity));
            item.set("message", Value::str(issue.message.clone()));
            item.set("value", Value::num(issue.value));
            item.set("limit", Value::num(issue.limit));
            issue_values.push(item);
        }
        root.set("issues", Value::Array(issue_values));
        root
    }

    pub fn to_json_string(&self) -> String {
        self.to_json().to_string_pretty()
    }
}

fn vec3_json(v: Vec3) -> Value {
    Value::Array(vec![Value::num(v.x), Value::num(v.y), Value::num(v.z)])
}

fn numbers(values: &[f64]) -> Value {
    Value::Array(
        values
            .iter()
            .map(|v| {
                if v.is_finite() {
                    Value::num(*v)
                } else {
                    Value::Null
                }
            })
            .collect(),
    )
}

fn u32s(values: &[u32]) -> Value {
    Value::Array(values.iter().map(|v| Value::num(*v as f64)).collect())
}

/// Run the full DFM pipeline.
pub fn analyze(mesh: &Mesh, options: DfmOptions) -> Result<DfmReport, DfmError> {
    if mesh.is_empty() {
        return Err(DfmError::EmptyMesh);
    }
    if !is_watertight_independent(mesh) {
        return Err(DfmError::NotWatertight);
    }
    let pull = options.pull.normalized().ok_or(DfmError::InvalidPull)?;
    if !options.min_draft_deg.is_finite()
        || !options.min_wall_thickness.is_finite()
        || options.min_wall_thickness <= 0.0
        || !options.min_feature_size.is_finite()
        || options.min_feature_size < 0.0
        || !options.tool_radius.is_finite()
        || options.tool_radius < 0.0
    {
        return Err(DfmError::InvalidOptions {
            reason: "DFM thresholds must be finite; wall thickness must be positive",
        });
    }

    let thickness = thickness::analyze(
        mesh,
        ThicknessOptions {
            max_samples: options.max_samples,
            threshold: options.min_wall_thickness,
            tolerance: options.tolerance,
            ..ThicknessOptions::default()
        },
    )?;
    let draft = draft::analyze(mesh, pull, options.min_draft_deg)?;
    let undercut = undercut::analyze(mesh, pull, options.tolerance.linear)?;
    let reach = reach::analyze(mesh, pull, options.tool_radius, options.tolerance.linear)?;
    let features = features::recognize(
        mesh,
        FeatureOptions {
            pull,
            min_diameter: options.min_feature_size.max(0.1),
            min_depth: 0.1,
            min_height: 0.1,
            ..FeatureOptions::default()
        },
    )?;

    let mut min_feature = thickness.stats.min;
    for f in &features.features {
        let size = match f.kind {
            FeatureKind::Hole => f.diameter,
            FeatureKind::Pocket | FeatureKind::Slot => f.width.min(f.length),
            FeatureKind::Boss => f.diameter,
            FeatureKind::Rib => f.width,
        };
        if size > 0.0 && size.is_finite() {
            min_feature = min_feature.min(size);
        }
    }

    let mut issues = Vec::new();
    if thickness.stats.min < options.min_wall_thickness {
        issues.push(DfmIssue {
            kind: IssueKind::ThinWall,
            severity: "error",
            message: format!(
                "minimum wall {:.3} mm is below the {:.3} mm limit",
                thickness.stats.min, options.min_wall_thickness
            ),
            value: thickness.stats.min,
            limit: options.min_wall_thickness,
        });
    }
    if !draft.offending_faces.is_empty() {
        issues.push(DfmIssue {
            kind: IssueKind::LowDraft,
            severity: "error",
            message: format!(
                "{} faces are below the {:.2} degree draft limit",
                draft.offending_faces.len(),
                options.min_draft_deg
            ),
            value: draft.min_angle_deg,
            limit: options.min_draft_deg,
        });
    }
    if !undercut.faces.is_empty() {
        issues.push(DfmIssue {
            kind: IssueKind::Undercut,
            severity: "error",
            message: format!(
                "{} reinforced undercut faces cover {:.1} mm^2",
                undercut.faces.len(),
                undercut.undercut_area
            ),
            value: undercut.ratio(),
            limit: 0.0,
        });
    }
    if reach.blocked_ratio() > 0.5 {
        issues.push(DfmIssue {
            kind: IssueKind::Unreachable,
            severity: "warning",
            message: format!(
                "{:.0}% of surface area is not reachable with a {:.2} mm tool",
                reach.blocked_ratio() * 100.0,
                options.tool_radius
            ),
            value: reach.blocked_ratio(),
            limit: 0.5,
        });
    }
    if min_feature < options.min_feature_size {
        issues.push(DfmIssue {
            kind: IssueKind::SmallFeature,
            severity: "error",
            message: format!(
                "minimum feature {:.3} mm is below the {:.3} mm limit",
                min_feature, options.min_feature_size
            ),
            value: min_feature,
            limit: options.min_feature_size,
        });
    }

    let pass = thickness.stats.min >= options.min_wall_thickness
        && draft.offending_faces.is_empty()
        && undercut.faces.is_empty()
        && min_feature >= options.min_feature_size;
    let features_summary = features.features.iter().map(|f| f.kind).collect();

    Ok(DfmReport {
        thickness,
        draft,
        undercut,
        reach,
        features,
        min_feature_size: min_feature,
        features_summary,
        pass,
        issues,
        options: DfmOptions {
            pull,
            ..options
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_mesh::primitives;

    #[test]
    fn report_for_plain_box_flags_draft_and_undercut() {
        let m = primitives::box_mesh(Vec3::new(20.0, 20.0, 10.0)).unwrap();
        let r = analyze(&m, DfmOptions::default()).unwrap();
        assert!(!r.pass);
        assert!(r.issues.iter().any(|i| i.kind == IssueKind::LowDraft));
        assert!(r.issues.iter().any(|i| i.kind == IssueKind::Undercut));
        assert!((r.thickness.stats.min - 10.0).abs() < 0.1);
        let json = r.to_json();
        assert_eq!(json.get("schema").unwrap().as_str(), Some("ingot.dfm.v1"));
        assert!(json.get("thickness").unwrap().get("face_thickness").is_some());
        assert!(!r.to_json_string().is_empty());
    }

    #[test]
    fn undercut_free_vertical_part_with_zero_draft_can_pass() {
        let m = primitives::plate_with_circular_hole(20.0, 20.0, 4.0, 3.0, 64).unwrap();
        let o = DfmOptions {
            min_draft_deg: 0.0,
            min_wall_thickness: 1.0,
            min_feature_size: 0.5,
            ..DfmOptions::default()
        };
        let r = analyze(&m, o).unwrap();
        // The bottom annulus is still an undercut for a +Z pull.
        assert!(!r.pass);
        assert!(r.undercut.undercut_area > 0.0);
        assert!(r.thickness.stats.min >= 1.0);
        assert!(r.features.features.iter().any(|f| f.kind == FeatureKind::Hole));
    }

    #[test]
    fn invalid_mesh_and_options_are_refused() {
        let mut open = Mesh::new();
        open.add_vertex(Vec3::ZERO).unwrap();
        open.add_vertex(Vec3::X).unwrap();
        open.add_vertex(Vec3::Y).unwrap();
        open.add_triangle(0, 1, 2).unwrap();
        assert_eq!(
            analyze(&open, DfmOptions::default()).unwrap_err(),
            DfmError::NotWatertight
        );
        let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
        let o = DfmOptions {
            min_wall_thickness: 0.0,
            ..DfmOptions::default()
        };
        assert!(analyze(&m, o).is_err());
    }
}
