//! Parametric sketching, features, and rebuild.

pub mod feature;
pub mod rebuild;
pub mod sketch;

pub use feature::{
    extrude, plate_with_hole_mesh, revolve, Feature, FeatureOp, FeatureTree, ShapeKind,
};
pub use rebuild::{rebuild, RebuildResult, StepResult};
pub use sketch::{Circle, Constraint, Line, Sketch, SketchError};

use ingot_bool::BooleanError;
use ingot_mesh::MeshError;

#[derive(Clone, Debug, PartialEq)]
pub enum ModelError {
    Sketch(SketchError),
    Boolean(BooleanError),
    Mesh(MeshError),
    Unsupported { reason: &'static str },
    InvalidParameter { reason: &'static str },
    NoBase,
    NoFeatures,
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ModelError::Sketch(e) => write!(f, "sketch error: {e}"),
            ModelError::Boolean(e) => write!(f, "boolean error: {e}"),
            ModelError::Mesh(e) => write!(f, "mesh error: {e}"),
            ModelError::Unsupported { reason } => write!(f, "unsupported: {reason}"),
            ModelError::InvalidParameter { reason } => write!(f, "invalid parameter: {reason}"),
            ModelError::NoBase => write!(f, "feature tree has no enabled base feature"),
            ModelError::NoFeatures => write!(f, "feature tree has no enabled features"),
        }
    }
}

impl std::error::Error for ModelError {}

impl From<SketchError> for ModelError {
    fn from(e: SketchError) -> Self {
        ModelError::Sketch(e)
    }
}

impl From<BooleanError> for ModelError {
    fn from(e: BooleanError) -> Self {
        ModelError::Boolean(e)
    }
}

impl From<MeshError> for ModelError {
    fn from(e: MeshError) -> Self {
        ModelError::Mesh(e)
    }
}
