//! A stack's stored components as a patch of the packet types, and back.

use std::sync::Arc;

use crate::model::item::{ComponentRefusal, ComponentRules};
use crate::protocol::generated::types::{ComponentPatch, DataComponent};
use crate::protocol::{Nbt, NbtCompound, Patch, VarInt};

use super::registries::Registries;
use super::table;

/// The patch of a `components` compound: `!name` takes a default away. What clients are not
/// told about is left out.
pub(super) fn load_patch(stored: &NbtCompound, regs: &Registries) -> ComponentPatch {
    let mut changes = Patch::<DataComponent, VarInt>::empty();
    for (key, value) in stored.iter() {
        if let Some(removed) = key.strip_prefix('!') {
            let id = regs.id("data_component_type", removed);
            changes.removed.extend(id.map(VarInt));
        } else if let Some(component) = table::load(key, value, regs) {
            changes.added.push(component);
        } else {
            tracing::debug!(
                minecraft.item.component = key,
                "a stored component is not sent"
            );
        }
    }
    ComponentPatch { changes }
}

/// The `components` compound of a patch.
pub(super) fn save_patch(patch: &ComponentPatch, regs: &Registries) -> NbtCompound {
    let mut out = NbtCompound::new();
    for component in &patch.changes.added {
        if let Some((name, value)) = table::save(component, regs) {
            out.insert(name, value);
        }
    }
    for id in &patch.changes.removed {
        if let Some(name) = regs.name("data_component_type", id.0) {
            out.insert(format!("!{name}"), Nbt::Compound(NbtCompound::new()));
        }
    }
    out
}

/// Turns stored components into packet components and back, with the registry IDs of the
/// instance's data.
#[derive(Debug, Clone, Default)]
pub struct ComponentCodec(Arc<Registries>);

impl ComponentCodec {
    /// A codec over registries, each with its entry names in the order of their IDs.
    #[must_use]
    pub fn new<'a>(registries: impl IntoIterator<Item = &'a (String, Vec<String>)>) -> Self {
        Self(Arc::new(Registries::new(registries)))
    }

    /// The ID of an entry of one of those registries.
    pub(crate) fn id(&self, registry: &str, entry: &str) -> Option<i32> {
        self.0.id(registry, entry)
    }

    /// The packet patch of a stored `components` compound.
    #[must_use]
    pub fn patch(&self, stored: &NbtCompound) -> ComponentPatch {
        load_patch(stored, &self.0)
    }

    /// The `components` compound of components that a client sent.
    #[must_use]
    pub fn stored<'a>(
        &self,
        added: impl IntoIterator<Item = &'a DataComponent>,
        removed: &[VarInt],
    ) -> NbtCompound {
        let patch = ComponentPatch {
            changes: Patch {
                added: added.into_iter().cloned().collect(),
                removed: removed.to_vec(),
            },
        };
        save_patch(&patch, &self.0)
    }
}

impl ComponentRules for ComponentCodec {
    fn read(&self, name: &str, value: &Nbt) -> Result<Nbt, ComponentRefusal> {
        let known = self.id("data_component_type", name).is_some();
        if !known || table::NEVER_SAVED.contains(&name) {
            return Err(ComponentRefusal::Unknown);
        }
        // One that the schema has no variant for cannot be checked.
        if !table::has_form(name) {
            return Ok(value.clone());
        }
        let component = table::load(name, value, &self.0);
        let stored = component.and_then(|c| table::save(&c, &self.0));
        stored.map(|(_, v)| v).ok_or(ComponentRefusal::Malformed)
    }
}
