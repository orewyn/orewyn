//! How the tables with a flag of their own are frozen and compared.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::kernel::worlds::{plugin_data, rays};

impl plugin_data::NamedEntities {
    pub(super) fn freeze(&self) -> Self {
        Self {
            wanted: AtomicBool::new(self.wanted.load(Ordering::Relaxed)),
            values: self.values.freeze(),
            tags: self.tags.freeze(),
        }
    }

    pub(super) fn same(&self, view: &Self) -> bool {
        self.values.same(&view.values) && self.tags.same(&view.tags)
    }
}

impl rays::Targets {
    pub(super) fn freeze(&self) -> Self {
        Self {
            wanted: AtomicBool::new(self.wanted.load(Ordering::Relaxed)),
            of: self.of.freeze(),
        }
    }

    pub(super) fn same(&self, view: &Self) -> bool {
        self.of.same(&view.of)
    }
}
