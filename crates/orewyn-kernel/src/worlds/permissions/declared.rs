//! The named permissions that there are, as `host:permissions/read` lists them.

use super::{Worlds, lock_err};

/// One named permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    /// The operator level that has it, after the config, or
    /// [`NO_LEVEL`](crate::model::permission::NO_LEVEL).
    pub level: u8,
    /// One line about it; empty if there is none.
    pub description: String,
    /// The plugin that declares it; `None` for one of Orewyn.
    pub plugin: Option<String>,
}

impl Worlds {
    /// Every named permission with its name, sorted by name.
    ///
    /// # Errors
    ///
    /// When the table cannot be reached.
    pub fn declared_permissions(&self) -> Result<Vec<(String, Declared)>, String> {
        let declared = self.permissions.read().map_err(|_| lock_err())?;
        Ok(declared
            .iter()
            .map(|(name, p)| (name.clone(), p.clone()))
            .collect())
    }
}
