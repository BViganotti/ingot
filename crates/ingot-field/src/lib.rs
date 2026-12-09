//! Ray casting, signed distance fields, and wall-thickness analysis.

pub mod raycast;
pub mod sdf;
pub mod thickness;

pub use raycast::{
    classify_point, gradient, intersections, nearest, solid_angle, FieldError, PointClass,
    RayCaster,
};
pub use sdf::{
    sample, sample_grid, signed_distance, GridError, GridOptions, SdfGrid, SdfSample,
};
pub use thickness::{
    analyze, normalize_thickness, vertex_heatmap, ThicknessError, ThicknessOptions,
    ThicknessResult, ThicknessSample, ThicknessStats,
};
