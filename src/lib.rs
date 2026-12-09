//! Ingot: a local CAD and manufacturability workbench.
//!
//! The root crate re-exports the kernel crates so that integration tests,
//! examples, and batch tools can use a single dependency.

pub use ingot_bool as boolean;
pub use ingot_cam as cam;
pub use ingot_dfm as dfm;
pub use ingot_field as field;
pub use ingot_json as json;
pub use ingot_math as math;
pub use ingot_mesh as mesh;
pub use ingot_model as model;
pub use ingot_studio as studio;
