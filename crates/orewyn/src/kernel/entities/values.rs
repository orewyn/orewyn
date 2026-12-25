//! Writes what plugins store on an entity
//! ([ADR i1034](../../../../../docs/adr/i1034-data-that-plugins-store-on-entities.md)).

use orewyn_shared::world::plugin_data;

use crate::kernel::tick::State;
use crate::kernel::worlds::EntityWrite;

impl State {
    /// [`Op::EntityData`](crate::kernel::worlds::Op::EntityData). The writes of a tick apply
    /// by plugin and not as they were asked, so what the plugin may do is checked again.
    pub(crate) fn write_entity_data(&mut self, write: &EntityWrite) {
        let id = self.entities.owned.get(&write.target);
        let Some(entity) = id.and_then(|id| self.entities.all.get_mut(id)) else {
            return;
        };
        let now = &entity.values;
        let next = plugin_data::checked(now, &write.plugin, &write.key, &write.entry)
            .and_then(|value| plugin_data::with(now, &write.key, value));
        if let Ok(next) = next {
            entity.values = next;
        }
    }
}
