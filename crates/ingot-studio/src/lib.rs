//! Embedded Studio server and part library.

pub mod assets;
pub mod parts;
pub mod server;

pub use parts::{part_mesh, parts, PartInfo};
pub use server::{StudioOptions, StudioServer};

use ingot_bool::BooleanError;
use ingot_cam::CamError;
use ingot_dfm::DfmError;
use ingot_json::JsonError;
use ingot_mesh::MeshError;
use ingot_model::ModelError;

#[derive(Clone, Debug, PartialEq)]
pub enum StudioError {
    UnknownPart { id: String },
    InvalidRequest(String),
    Io(String),
    Json(JsonError),
    Mesh(MeshError),
    Boolean(BooleanError),
    Dfm(DfmError),
    Model(ModelError),
    Cam(CamError),
}

impl std::fmt::Display for StudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StudioError::UnknownPart { id } => write!(f, "unknown part: {id}"),
            StudioError::InvalidRequest(msg) => write!(f, "invalid request: {msg}"),
            StudioError::Io(msg) => write!(f, "I/O error: {msg}"),
            StudioError::Json(e) => write!(f, "JSON error: {e}"),
            StudioError::Mesh(e) => write!(f, "mesh error: {e}"),
            StudioError::Boolean(e) => write!(f, "boolean error: {e}"),
            StudioError::Dfm(e) => write!(f, "DFM error: {e}"),
            StudioError::Model(e) => write!(f, "model error: {e}"),
            StudioError::Cam(e) => write!(f, "CAM error: {e}"),
        }
    }
}

impl std::error::Error for StudioError {}

impl From<JsonError> for StudioError {
    fn from(e: JsonError) -> Self {
        StudioError::Json(e)
    }
}

impl From<MeshError> for StudioError {
    fn from(e: MeshError) -> Self {
        StudioError::Mesh(e)
    }
}

impl From<BooleanError> for StudioError {
    fn from(e: BooleanError) -> Self {
        StudioError::Boolean(e)
    }
}

impl From<DfmError> for StudioError {
    fn from(e: DfmError) -> Self {
        StudioError::Dfm(e)
    }
}

impl From<ModelError> for StudioError {
    fn from(e: ModelError) -> Self {
        StudioError::Model(e)
    }
}

impl From<CamError> for StudioError {
    fn from(e: CamError) -> Self {
        StudioError::Cam(e)
    }
}
