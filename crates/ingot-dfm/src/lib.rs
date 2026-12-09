//! Design-for-manufacturability checks and deterministic feature recognition.

pub mod draft;
pub mod features;
pub mod reach;
pub mod report;
pub mod undercut;

pub use draft::{DraftReport, DraftStatus, FaceDraft};
pub use features::{recognize, Feature, FeatureKind, FeatureOptions, FeatureReport};
pub use reach::ReachReport;
pub use report::{analyze, DfmIssue, DfmOptions, DfmReport, IssueKind};
pub use undercut::{UndercutFace, UndercutReason, UndercutReport};

use ingot_field::{FieldError, ThicknessError};
use ingot_mesh::MeshError;

/// Typed DFM failure.
#[derive(Clone, Debug, PartialEq)]
pub enum DfmError {
    EmptyMesh,
    InvalidPull,
    NotWatertight,
    InvalidOptions { reason: &'static str },
    Thickness(ThicknessError),
    Field(FieldError),
    Mesh(MeshError),
}

impl std::fmt::Display for DfmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DfmError::EmptyMesh => write!(f, "mesh is empty"),
            DfmError::InvalidPull => write!(f, "pull direction must be finite and non-zero"),
            DfmError::NotWatertight => write!(f, "DFM analysis requires a watertight mesh"),
            DfmError::InvalidOptions { reason } => write!(f, "invalid options: {reason}"),
            DfmError::Thickness(e) => write!(f, "thickness analysis failed: {e}"),
            DfmError::Field(e) => write!(f, "field analysis failed: {e}"),
            DfmError::Mesh(e) => write!(f, "mesh error: {e}"),
        }
    }
}

impl std::error::Error for DfmError {}

impl From<ThicknessError> for DfmError {
    fn from(e: ThicknessError) -> Self {
        DfmError::Thickness(e)
    }
}

impl From<FieldError> for DfmError {
    fn from(e: FieldError) -> Self {
        DfmError::Field(e)
    }
}

impl From<MeshError> for DfmError {
    fn from(e: MeshError) -> Self {
        DfmError::Mesh(e)
    }
}
