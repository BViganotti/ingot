//! 2.5D CAM preview: cross-section slicing, offsets, toolpaths, checks, G-code.

pub mod gcode;
pub mod interference;
pub mod toolpath;

pub use gcode::{to_gcode, GcodeOptions};
pub use interference::{
    check as check_interference, Gouge, InterferenceOptions, InterferenceReport,
};
pub use toolpath::{
    generate, offset_polygon, signed_area2, slice, MoveKind, Operation, PathSegment, Toolpath,
    ToolpathOptions,
};

#[derive(Clone, Debug, PartialEq)]
pub enum CamError {
    EmptyMesh,
    NotWatertight,
    InvalidOptions { reason: &'static str },
    NoToolpath,
    OpenContour { vertex: usize },
}

impl std::fmt::Display for CamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CamError::EmptyMesh => write!(f, "mesh is empty"),
            CamError::NotWatertight => write!(f, "CAM generation requires a watertight mesh"),
            CamError::InvalidOptions { reason } => write!(f, "invalid options: {reason}"),
            CamError::NoToolpath => write!(f, "no toolpath could be generated"),
            CamError::OpenContour { vertex } => {
                write!(f, "slice contour is not a closed loop at vertex {vertex}")
            }
        }
    }
}

impl std::error::Error for CamError {}
