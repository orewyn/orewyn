//! The events that this instance knows: the host's and those that plugins define.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_contracts::{EventDef, Manifest, PluginId, host_events};

/// Every event type, numbered in ID order, with the plugin that defines it, if one does.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    numbers: BTreeMap<String, usize>,
    defs: Vec<Arc<EventDef>>,
    definers: Vec<Option<PluginId>>,
}

impl Catalog {
    /// The host events and the events that these plugins define.
    #[must_use]
    pub fn build<'a>(manifests: impl Iterator<Item = &'a Manifest>) -> Self {
        let mut all: BTreeMap<String, (EventDef, Option<PluginId>)> = host_events()
            .iter()
            .map(|e| (e.id.clone(), (e.clone(), None)))
            .collect();
        for m in manifests {
            for (id, def) in &m.defines {
                all.insert(id.clone(), (def.clone(), Some(m.id.clone())));
            }
        }
        let numbers = all.keys().cloned().zip(0..).collect();
        let (defs, definers) = all
            .into_values()
            .map(|(def, definer)| (Arc::new(def), definer))
            .unzip();
        Self {
            numbers,
            defs,
            definers,
        }
    }

    /// The number of an event: its place in [`Catalog::all`].
    #[must_use]
    pub fn number(&self, event: &str) -> Option<usize> {
        self.numbers.get(event).copied()
    }

    /// The definition of an event.
    #[must_use]
    pub fn get(&self, event: &str) -> Option<&EventDef> {
        self.defs.get(self.number(event)?).map(Arc::as_ref)
    }

    /// The definition of an event, to keep while the kernel is borrowed.
    pub(crate) fn shared(&self, event: &str) -> Option<Arc<EventDef>> {
        self.defs.get(self.number(event)?).map(Arc::clone)
    }

    /// The plugin that defines an event and runs its apply hook.
    #[must_use]
    pub fn definer(&self, event: &str) -> Option<&PluginId> {
        self.definers.get(self.number(event)?)?.as_ref()
    }

    /// Every event, in ID order.
    pub fn all(&self) -> impl Iterator<Item = &EventDef> {
        self.defs.iter().map(Arc::as_ref)
    }
}
