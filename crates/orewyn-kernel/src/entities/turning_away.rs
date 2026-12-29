//! The projectiles that a mob turns away, as the mind of its mobs says
//! ([ADR-3182](../../../../docs/adr/ADR-3182-the-mind-of-a-mob-says-which-projectiles-it-turns-away.md)).

use orewyn_shared::world::mobs::{projectile_bit, projectile_set};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use orewyn_contracts::logs::{self, Quote};

impl State {
    /// Has the mob turn the projectile types of `names` away from now on. A list that the
    /// core does not take is refused and logged.
    pub(super) fn set_turns_away(&mut self, id: EntityId, names: &[String]) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        match projectile_set(names) {
            Some(set) => e.turns_away = set,
            None => self.refuse_turning_away(id),
        }
    }

    /// Whether the mob `target` turns a projectile of the entity type `kind` away.
    pub(crate) fn turns_away(&self, target: EntityId, kind: &str) -> bool {
        let set = self.entities.all.get(&target).map_or(0, |e| e.turns_away);
        projectile_bit(kind).is_some_and(|bit| set & bit != 0)
    }

    fn refuse_turning_away(&self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let chunks = self.chunks.get(e.world());
        let mobs = chunks.and_then(|c| c.providers.mobs.as_ref());
        let Some(plugin) = mobs.and_then(|m| m.plugin()) else {
            return;
        };
        let kind = e.kind.info().map_or("", |k| k.name);
        let why = format!("the projectiles that a `{kind}` turns away are not ones");
        if let Some(why) = logs::quote(plugin, Quote::Refusal, why) {
            tracing::warn!(
                plugin.id = %plugin,
                exception.message = %why,
                "what a mob turns away refused"
            );
        }
    }
}
