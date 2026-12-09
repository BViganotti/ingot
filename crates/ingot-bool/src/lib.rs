//! Mesh booleans with an explicit validation contract.

pub mod arrangement;
pub mod boolean;
pub mod classify;

pub use arrangement::{BspLimits, BspNode, BspTree, Plane, Polygon};
pub use boolean::{
    boolean, boxes, intersect, subtract, union, BooleanError, BooleanOp, BooleanOptions,
    BooleanResult,
};
pub use classify::{
    edge_diagnostics, point_inside, volume, winding_number, EdgeDiagnostics,
};
