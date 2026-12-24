//! The error of the chunk model.

use crate::world::prelude::*;
/// Why chunk data was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WorldError {
    /// The data breaks a rule of the chunk model.
    #[error("invalid chunk data: {0}")]
    Invalid(String),
    /// The bytes ended early or have a wrong tag.
    #[error("malformed chunk bytes: {0}")]
    Malformed(&'static str),
    /// A registry report could not be read.
    #[error("registry: {0}")]
    Registry(String),
}
