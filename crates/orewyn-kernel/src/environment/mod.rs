//! What the world does to players: once a tick the blocks around them, the world border, the
//! falling blocks that hit them and, on each move, their falls
//! ([ADR-0267](../../../../docs/adr/ADR-0267-environment-damage-reads-the-blocks-around-a-player.md)).
//! The rules are [`crate::kernel::combat`]'s; a hit goes through the same event and stages as a
//! melee hit.

use crate::model::{CombatCommand, GameMode, PlayerCommand};
use orewyn_shared::world::Vec3;
use orewyn_shared::world::border::Bounds;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::combat::{Effect, Exposure, Surroundings};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

pub(crate) mod fall;
mod fall_deeds;
mod footing;
mod gas;
mod glide;
mod hazards;
mod inside;
pub(crate) mod surroundings;

impl State {
    /// One tick of what the surroundings do to each player.
    pub(crate) fn tick_environment(&mut self) {
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            self.expose(player);
            self.tick_footing(player);
            self.breathe_gas(player);
            self.tick_glide(player);
        }
        self.expose_mobs();
        self.run_douses();
        self.end_falls();
    }

    fn expose(&mut self, player: EntityId) {
        // The dead take nothing, and their respawn starts them anew.
        if self.deaths.is_dead(player) {
            return;
        }
        let mode = self.worlds.with_row(player, |c| c.mode);
        let spared = matches!(mode, Some(GameMode::Creative | GameMode::Spectator));
        let Some(mut at) = self.surroundings(player) else {
            return;
        };
        at.border = self.border_harm(player);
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
        if at.eyes_in_water && self.saves_breath(player) {
            at.water_breathing = true;
            at.holds_air = true;
        }
        // Only a burning player uses up a cauldron, and only one who may change it.
        let burning = self.exposure(player).burning();
        at.cauldron = at
            .cauldron
            .filter(|&pos| burning && self.may_change_all(player, [pos]).is_ok());
        let age = self.tick;
        let exposure = self.exposure(player);
        let before = *exposure;
        if spared {
            *exposure = Exposure::default();
        }
        let harms = exposure.tick(&at, age);
        let after = *exposure;
        // Powder snow puts the fire out, and a player who was alight melts it.
        if before.burning() && at.powder_snow {
            self.melt_powder_snow(player);
        }
        self.show_exposure(player, &before, &after);
        if let Some(pos) = at.cauldron {
            self.lower_cauldron_of(player, pos);
        }
        if at.wither_rose {
            self.wither_player(player);
        }
        for (kind, amount) in harms {
            self.harm(player, kind, amount);
        }
    }

    /// Whether Respiration lets the player lose no air in this tick: of `n + 1` ticks
    /// it spares `n`, where `n` is the oxygen bonus.
    fn saves_breath(&self, player: EntityId) -> bool {
        let bonus = self.attribute(player, "oxygen_bonus", 0.0).total();
        let drawn = TickRandom::new(&[self.tick, player.0]).next_u64() % 1_000_000;
        #[expect(clippy::cast_precision_loss, reason = "below a million")]
        let drawn = drawn as f64 / 1_000_000.0;
        bonus > 0.0 && drawn >= 1.0 / (bonus + 1.0)
    }

    /// What the border of a player's world does to it now.
    fn border_harm(&mut self, player: EntityId) -> Option<f32> {
        let p = *self.activity.positions.get(&player)?;
        let height = self.player_height(player);
        let body = Aabb::of_entity([p.x, p.y, p.z].into(), surroundings::WIDTH, height);
        let area = Bounds {
            min_x: body.min.x,
            min_z: body.min.z,
            max_x: body.max.x,
            max_z: body.max.z,
        };
        let world = self.members.get(&player)?.clone();
        self.border_of(&world)
            .damage(Vec3::new(p.x, 0.0, p.z), area)
    }

    /// Tells the clients about the flames, the air bubbles and the frost.
    pub(super) fn show_exposure(&mut self, player: EntityId, before: &Exposure, after: &Exposure) {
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
