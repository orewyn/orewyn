//! Why a store call failed.

use super::EntityId;

/// Why a store call failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// The component type is not defined.
    #[error("unknown component {0}")]
    UnknownComponent(String),
    /// The row has the wrong size.
    #[error("component {component} rows are {expected} bytes, not {got}")]
    WrongSize {
        /// The component.
        component: String,
        /// The size of a row.
        expected: usize,
        /// The size given.
        got: usize,
    },
    /// The entity does not exist.
    #[error("no entity {0:?}")]
    NoEntity(EntityId),
}
