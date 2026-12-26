//! The critical plugins, as the kernel last worked them out, for the thread that reloads.

use std::collections::BTreeMap;
use std::sync::{PoisonError, RwLock};

use crate::plugin::PluginId;

use super::Worlds;

pub(super) type Critical = RwLock<BTreeMap<PluginId, String>>;

impl Worlds {
    /// The critical plugins, each with what makes it so.
    pub(crate) fn critical(&self) -> BTreeMap<PluginId, String> {
        self.critical
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn set_critical(&self, plugins: BTreeMap<PluginId, String>) {
        *self
            .critical
            .write()
            .unwrap_or_else(PoisonError::into_inner) = plugins;
    }
}
