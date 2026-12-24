//! The events that this instance knows: the host's and those that plugins define.

use std::collections::BTreeMap;

use crate::plugin::{EventDef, Manifest, PluginId, host_events};

/// Every event type, with the plugin that defines it, if one does.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    defs: BTreeMap<String, EventDef>,
    definers: BTreeMap<String, PluginId>,
}

impl Catalog {
    /// The host events and the events that these plugins define.
    #[must_use]
    pub fn build<'a>(manifests: impl Iterator<Item = &'a Manifest>) -> Self {
        let mut c = Self::default();
        for e in host_events() {
            c.defs.insert(e.id.clone(), e.clone());
        }
        for m in manifests {
            for (id, def) in &m.defines {
                c.defs.insert(id.clone(), def.clone());
                c.definers.insert(id.clone(), m.id.clone());
            }
        }
        c
    }

    /// The definition of an event.
    #[must_use]
    pub fn get(&self, event: &str) -> Option<&EventDef> {
        self.defs.get(event)
    }

    /// The plugin that defines an event and runs its apply hook.
    #[must_use]
    pub fn definer(&self, event: &str) -> Option<&PluginId> {
        self.definers.get(event)
    }

    /// Every event, in ID order.
    pub fn all(&self) -> impl Iterator<Item = &EventDef> {
        self.defs.values()
    }
}
