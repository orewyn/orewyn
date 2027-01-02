//! Who is told of a death.

use crate::kernel::combat::DamageKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tick::world::Held;
use crate::model::{CombatCommand, DeathMessage, PlayerCommand};
use orewyn_shared::world::game_rules::SHOW_DEATH_MESSAGES;

use super::message_of;

impl State {
    /// Tells everyone who may read it that `player` of `world` died.
    pub(super) fn tell_death(&mut self, player: EntityId, world: &str, message: &DeathMessage) {
        let dead = self.player_name(player);
        for other in self.players_of(world) {
            if self.worlds.tells_death(&dead, &self.player_name(other)) {
                let told = CombatCommand::Announce(message.clone());
                self.send_command(other, PlayerCommand::Combat(told));
            }
        }
        let message = message.clone();
        self.at_step_end(world, Held::Death { dead, message });
    }

    /// Tells the owner of a tamed mob that it died, wherever they are, as vanilla does.
    pub(crate) fn mourn(&mut self, mob: EntityId, kind: DamageKind, killer: Option<EntityId>) {
        let Some(e) = self.entities.all.get(&mob) else {
            return;
        };
        let Some(tame) = e.tame else {
            return;
        };
        let world = e.world().clone();
        let shown = self.rules_of(&world).bool(SHOW_DEATH_MESSAGES);
        if !shown {
            return;
        }
        let owner = uuid::Uuid::from_bytes(tame.owner);
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let Some(kind) = data.damage_type(kind) else {
            return;
        };
        let killer = self.slayer(killer);
        let message = message_of(&data, kind, self.entity_name(mob), killer.as_ref());
        let told = PlayerCommand::Combat(CombatCommand::Announce(message));
        let here = self.players.get(&owner).copied();
        match here.filter(|p| self.members.get(p) == Some(&world)) {
            Some(owner) => {
                self.send_command(owner, told);
            }
            None => self.at_step_end(&world, Held::Player(owner, told)),
        }
    }
}
