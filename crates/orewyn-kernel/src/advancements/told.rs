//! The deeds of a plugin that are about entities, which the kernel reads itself.

use uuid::Uuid;

use crate::kernel::combat::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Deed, DeedEntity, ToldDeed};

impl State {
    /// Keeps on the body of `mob` what a player killed and how, for as long as it lies there.
    pub(crate) fn remember_kill(
        &mut self,
        mob: EntityId,
        killer: EntityId,
        victim: &DeedEntity,
        source: Source,
    ) {
        if !self.members.contains_key(&killer) {
            return;
        }
        let blow = self.deed_blow(source, Some(killer));
        if let Some(mob) = self.entities.all.get_mut(&mob) {
            mob.wounds.slain = Some(Box::new((Box::new(victim.clone()), blow)));
        }
    }

    /// The entity `uuid` of the player's world.
    pub(crate) fn entity_beside(&self, player: EntityId, uuid: Uuid) -> Option<EntityId> {
        let world = self.members.get(&player);
        let here = |id: &EntityId| {
            let entity = self.entities.all.get(id);
            entity.is_some_and(|e| Some(e.world()) == world)
        };
        self.any_by_uuid(uuid).filter(here)
    }

    /// Tells the advancements of a zombie villager that a plugin cured.
    pub(crate) fn cured_elsewhere(&mut self, player: EntityId, zombie: Uuid, villager: Uuid) {
        let zombie = self.entity_beside(player, zombie);
        let (Some(zombie), Some(villager)) = (zombie, self.entity_beside(player, villager)) else {
            return;
        };
        let zombie = self.deed_entity(zombie);
        let (Some(zombie), Some(villager)) = (zombie, self.deed_entity(villager)) else {
            return;
        };
        self.deed(player, || {
            Deed::Told(ToldDeed::CuredZombieVillager { zombie, villager })
        });
    }

    /// Tells the advancements of a catalyst that bloomed where `mob` died.
    pub(crate) fn bloomed_elsewhere(&mut self, player: EntityId, mob: Uuid) {
        let body = self.entity_beside(player, mob);
        let body = body.and_then(|id| self.entities.all.get(&id));
        let Some((victim, blow)) = body.and_then(|e| e.wounds.slain.as_deref()).cloned() else {
            return;
        };
        self.deed(player, || {
            Deed::Told(ToldDeed::KillNearSculkCatalyst { victim, blow })
        });
    }
}
