//! What the world does to players: once a tick the blocks around them, the falling blocks that
//! hit them and, on each move, their falls
//! ([ADR i0197](../../../../docs/adr/i0197-environment-damage-reads-the-blocks-around-a-player.md)).
//! The rules are [`crate::kernel::combat`]'s; a hit goes through the same event and stages as a
//! melee hit.

use crate::model::{CombatCommand, GameMode, PlayerCommand};

use crate::kernel::combat::{Effect, Exposure, Surroundings};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod fall;
mod surroundings;

impl State {
    /// One tick of what the surroundings do to each player.
    pub(crate) fn tick_environment(&mut self) {
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            self.expose(player);
        }
        self.drop_on_players();
    }

    fn expose(&mut self, player: EntityId) {
        // The dead take nothing, and their respawn starts them anew.
        if self.deaths.is_dead(player) {
            return;
        }
        let mode = self.worlds.client_of(player).map(|c| c.mode);
        let spared = matches!(mode, Some(GameMode::Creative | GameMode::Spectator));
        let Some(mut at) = self.surroundings(player) else {
            return;
        };
        // Creative and spectator players only fall out of the world.
        if spared {
            at = Surroundings {
                below_world: at.below_world,
                ..Surroundings::default()
            };
        }
        let living = self.living(player);
        let gills = living.has(Effect::WaterBreathing) || living.has(Effect::ConduitPower);
        let nautilus = living.has(Effect::BreathOfTheNautilus);
        at.water_breathing = gills || nautilus;
        at.holds_air = nautilus && !gills;
        let age = self.tick;
        let exposure = self.exposure(player);
        let before = *exposure;
        if spared {
            *exposure = Exposure::default();
        }
        let harms = exposure.tick(&at, age);
        let after = *exposure;
        self.show_exposure(player, &before, &after);
        for (kind, amount) in harms {
            self.harm(player, kind, amount);
        }
    }

    /// Tells the clients about the flames, the air bubbles and the frost.
    fn show_exposure(&mut self, player: EntityId, before: &Exposure, after: &Exposure) {
        if before.burning() != after.burning() {
            self.body(player).stance.burning = after.burning();
            self.resend_stance(player);
        }
        if before.air != after.air {
            let air = PlayerCommand::Combat(CombatCommand::Air(after.air));
            self.send_command(player, air);
        }
        if before.frozen != after.frozen {
            let frozen = PlayerCommand::Combat(CombatCommand::Frozen(after.frozen));
            self.send_command(player, frozen);
        }
    }
}
