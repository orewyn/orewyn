//! The projectiles that a mob turns away or throws back, as the mind of its mobs says
//! ([ADR-3182](../../../../docs/adr/ADR-3182-the-mind-of-a-mob-says-which-projectiles-it-turns-away.md),
//! [ADR-3190](../../../../docs/adr/ADR-3190-a-mob-that-throws-a-projectile-back-is-not-hit.md)).

use orewyn_shared::world::mobs::{ThrowBack, projectile_bit, projectile_set};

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

    /// Has the mob throw `throws` back from now on, or refuses and logs it.
    pub(super) fn set_throws_back(&mut self, id: EntityId, throws: &ThrowBack) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        match throws.set() {
            Some(set) => e.throws_back = (set, throws.sound.clone()),
            None => self.refuse_turning_away(id),
        }
    }

    /// The sound with which the mob `target` throws a projectile of the entity type `kind`
    /// back, empty for none. `None` where it does not throw it back.
    pub(crate) fn throws_back(&self, target: EntityId, kind: &str) -> Option<&str> {
        let (set, sound) = &self.entities.all.get(&target)?.throws_back;
        let thrown = projectile_bit(kind).is_some_and(|bit| set & bit != 0);
        thrown.then_some(sound.as_str())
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
