//! The blows, hurts and kills that advancements are told of.

use crate::kernel::combat::{Outcome, Source};
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Deed, DeedBlow, DeedEntity};

impl State {
    /// The type of a player or an entity, with its namespace.
    pub(crate) fn type_of(&self, id: EntityId) -> Option<String> {
        if self.members.contains_key(&id) {
            return Some("minecraft:player".to_owned());
        }
        let info = self.entities.all.get(&id)?.kind.info()?;
        Some(format!("minecraft:{}", info.name))
    }

    /// What a blow of `attacker` from `source` was made of.
    pub(crate) fn deed_blow(&self, source: Source, attacker: Option<EntityId>) -> DeedBlow {
        let data = self.player_settings.combat.as_ref();
        let kind = data.and_then(|d| d.damage_type(source.kind));
        let by = attacker.and_then(|a| self.type_of(a));
        let direct = source.direct.map(|d| format!("minecraft:{d}"));
        DeedBlow {
            kind: kind.map_or_else(String::new, crate::kernel::combat::DamageType::id),
            direct: direct.or_else(|| by.clone()),
            source: by,
        }
    }

    /// A blow hurt a player or a mob, or a shield stopped it, with this `outcome`: told to
    /// a player who was hit, and to a player who struck. Call it before the blow kills,
    /// which drops the gear.
    pub(crate) fn hit_deeds(&mut self, blow: &Blow, outcome: &Outcome, blocked: bool) {
        let taken = outcome.resolved.health + outcome.resolved.absorbed;
        let told = self.deed_blow(blow.source, blow.attacker);
        let dealt = blow.amount;
        let hit = |struck| Deed::Hit {
            struck,
            dealt,
            taken,
            blocked,
            blow: told.clone(),
        };
        self.deed(blow.target, || hit(None));
        if let Some(attacker) = blow.attacker {
            self.deed_about(attacker, blow.target, |struck| hit(Some(struck)));
        }
    }

    /// `killer` killed `victim`, by the blow from `source`.
    pub(crate) fn kill_deeds(&mut self, killer: EntityId, victim: Box<DeedEntity>, source: Source) {
        let blow = self.deed_blow(source, Some(killer));
        let kind = victim.kind.clone();
        self.deed(killer, || Deed::Killed { victim, blow });
        let Some(arrow) = source.arrow else {
            return;
        };
        let entity = self.entities.all.get_mut(&EntityId(arrow.entity));
        let flying = entity.and_then(|e| e.shot.as_mut()?.arrow.as_mut());
        let victims = match flying.filter(|_| arrow.pierces) {
            Some(flying) => {
                flying.killed.push(kind);
                flying.killed.clone()
            }
            None => vec![kind],
        };
        let crossbow = arrow.crossbow;
        self.deed(killer, || Deed::KilledByArrow { victims, crossbow });
    }
}
