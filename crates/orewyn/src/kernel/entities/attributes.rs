//! What one mob has of its own, as the provider of its mobs gives it
//! ([ADR-0746](../../../../../docs/adr/ADR-0746-each-mob-has-the-attributes-that-its-provider-gives-it.md)).

use orewyn_shared::world::mobs::MobAttributes;

use super::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::plugin::logs::{self, Quote};

impl Entity {
    /// The `max_health` that it has of its own: what a plugin set, else that of its body,
    /// else that of its attributes.
    pub(super) fn own_max_health(&self) -> Option<f32> {
        let body = self.body.as_ref().map(|body| body.health);
        let given = self.attributes.map(|a| a.health);
        self.max_health.or(body).or(given)
    }
}

impl State {
    /// Gives `id` the values, which its viewers are told. Values that no mob has are refused.
    pub(super) fn give_attributes(&mut self, id: EntityId, attributes: MobAttributes) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        if !attributes.is_valid() {
            self.refuse_attributes(id);
            return;
        }
        if e.attributes == Some(attributes) {
            return;
        }
        e.attributes = Some(attributes);
        e.parents = None;
        e.wounds.health = e.wounds.health.map(|h| h.min(attributes.health));
        let world = e.world().clone();
        self.tracking.attributes(world, id);
    }

    fn refuse_attributes(&self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let chunks = self.chunks.get(e.world());
        let mobs = chunks.and_then(|c| c.providers.mobs.as_ref());
        let Some(plugin) = mobs.and_then(|m| m.plugin()) else {
            return;
        };
        let kind = e.kind.info().map_or("", |k| k.name);
        let why = format!("the attributes of a `{kind}` are out of bounds");
        if let Some(why) = logs::quote(plugin, Quote::Refusal, why) {
            tracing::warn!(
                plugin.id = %plugin,
                exception.message = %why,
                "the attributes of a mob refused"
            );
        }
    }
}
