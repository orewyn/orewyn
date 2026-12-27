//! What the instance knows of item components: a seam, so that the kernel knows no packet
//! type.

use crate::wire::Nbt;

/// Why a component that a command wrote is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentRefusal {
    /// There is no component of this name that can be written.
    Unknown,
    /// The value is not one of this component.
    Malformed,
}

/// Reads the components that a command writes.
pub trait ComponentRules: std::fmt::Debug + Send + Sync {
    /// The stored form of `value`, written for the component `name`, a full ID.
    ///
    /// # Errors
    ///
    /// There is no such component, or the value is not one of it.
    fn read(&self, name: &str, value: &Nbt) -> Result<Nbt, ComponentRefusal>;
}
