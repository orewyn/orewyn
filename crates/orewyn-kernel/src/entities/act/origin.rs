//! Where a hit comes from.

use uuid::Uuid;

/// Where a hit comes from, as vanilla's `damage` says it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origin {
    /// A point.
    At([f64; 3]),
    /// The entity `by` that touches the victim, and the one that caused it.
    By {
        /// What the knockback pushes away from.
        by: Uuid,
        /// Who the death message names.
        cause: Uuid,
    },
}
