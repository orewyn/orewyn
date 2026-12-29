//! What the provider of a world's mobs sets on how one looks
//! ([ADR-0726](../../../../../docs/adr/ADR-0726-the-provider-of-mobs-sets-how-they-look.md)).

use orewyn_shared::world::mobs::MobLooks;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::appearance::mob_looks;
use orewyn_contracts::logs::{self, Quote};

impl State {
    /// Shows `looks` on the mob `id`. Clients get what changes, and it is saved with the mob.
    pub(super) fn dress(&mut self, id: EntityId, looks: &MobLooks) {
        let looks = self.sit_or_stand(id, looks);
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return;
        };
        let key = match mob_looks(kind, &e.metadata, &looks) {
            Ok(changed) => {
                let before = e.peek();
                e.describe(changed);
                return self.sound_shell(id, before);
            }
            Err(key) => key,
        };
        let chunks = self.chunks.get(e.world());
        let mobs = chunks.and_then(|c| c.providers.mobs.as_ref());
        let Some(plugin) = mobs.and_then(|m| m.plugin()) else {
            return;
        };
        let why = format!("`{key}` of a `{kind}` cannot be that");
        if let Some(why) = logs::quote(plugin, Quote::Refusal, why) {
            tracing::warn!(
                plugin.id = %plugin,
                exception.message = %why,
                "the looks of a mob refused"
            );
        }
    }
}
