//! Death and respawn of players
//! ([ADR i0200](../../../../docs/adr/i0200-death-and-respawn.md)).
//!
//! A dead player stays where it fell, does nothing and takes nothing until its client asks to
//! respawn.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::game_rules::{IMMEDIATE_RESPAWN, KEEP_INVENTORY, SHOW_DEATH_MESSAGES};

use crate::model::statistics::StatType;
use crate::model::{CombatCommand, Experience, GameMode, PlayerCommand, WorldInfo};

use crate::kernel::combat::{DamageKind, death_experience, death_message};
use crate::kernel::lifecycle::{ENTERED, LEFT};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

mod place;

/// Ticks that others see a dead player fall, before it is gone, as vanilla.
const FALLING_TICKS: u64 = 20;

/// Who is dead, and who just came back.
#[derive(Debug, Default)]
pub(crate) struct Deaths {
    /// The tick at which each dead player died.
    dead: BTreeMap<EntityId, u64>,
    /// Players that respawned in this tick. Tracking leaves them out once, so that the
    /// others, and the player's own client, see them anew.
    revived: BTreeSet<EntityId>,
    /// Players that died since tracking last looked.
    fell: Vec<EntityId>,
    /// Players that a death in a hardcore world left as spectators.
    out: BTreeSet<EntityId>,
}

impl Deaths {
    pub(crate) fn is_dead(&self, player: EntityId) -> bool {
        self.dead.contains_key(&player)
    }

    /// Whether others and the player itself are not to be tracked this tick.
    pub(crate) fn is_revived(&self, player: EntityId) -> bool {
        self.revived.contains(&player)
    }

    /// Whether the body has finished falling, so that nobody sees it.
    pub(crate) fn is_gone(&self, player: EntityId, tick: u64) -> bool {
        self.dead
            .get(&player)
            .is_some_and(|&died| tick - died >= FALLING_TICKS)
    }

    /// Whether a hardcore death left the player a spectator.
    pub(crate) fn is_out(&self, player: EntityId) -> bool {
        self.out.contains(&player)
    }

    pub(crate) fn put_out(&mut self, player: EntityId) {
        self.out.insert(player);
    }

    /// Those that died since the last call.
    pub(crate) fn take_fallen(&mut self) -> Vec<EntityId> {
        self.revived.clear();
        std::mem::take(&mut self.fell)
    }

    pub(crate) fn forget(&mut self, player: EntityId) {
        self.dead.remove(&player);
        self.revived.remove(&player);
        self.out.remove(&player);
    }
}

impl State {
    /// Kills a player whose health is gone: what it drops, what everyone is told and its
    /// death screen.
    pub(crate) fn die(&mut self, player: EntityId, kind: DamageKind, killer: Option<EntityId>) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        self.deaths.dead.insert(player, self.tick);
        self.deaths.fell.push(player);
        self.lower_shield(player);
        self.projectiles.lower_bow(player);
        // A dig and a portal travel end with the player.
        self.blocks.forget(player);
        self.portals.forget(player);
        let rules = self.rules_of(&world);
        self.drop_at_death(player, rules.bool(KEEP_INVENTORY));
        self.count_death(player, killer);
        self.end_effects(player);
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let Some(kind) = data.damage_type(kind) else {
            return;
        };
        let killer = killer.map(|k| self.player_name(k));
        let message = death_message(kind, self.player_name(player), killer);
        tracing::info!(
            "{} died: {} {:?}",
            message.args[0],
            message.key,
            message.args
        );
        let shown = rules.bool(SHOW_DEATH_MESSAGES);
        if shown {
            let everyone: Vec<EntityId> = self.players.values().copied().collect();
            for other in everyone {
                let told = CombatCommand::Announce(message.clone());
                self.send_command(other, PlayerCommand::Combat(told));
            }
        }
        let died = CombatCommand::Died {
            message: shown.then_some(message),
            immediate: rules.bool(IMMEDIATE_RESPAWN),
        };
        self.send_command(player, PlayerCommand::Combat(died));
    }

    /// Throws what a dead player carried and drops its experience, unless the world keeps
    /// them.
    fn drop_at_death(&mut self, player: EntityId, keep: bool) {
        // Puts what an open screen holds back first.
        self.close_screen(player, true);
        let spectator = self.game_mode(player) == GameMode::Spectator;
        if keep || spectator {
            return;
        }
        let level = self.experience(player).level;
        let inventory = self.inventory(player);
        // The result of the crafting grid is only a preview of what closing gave back.
        inventory.own[0] = None;
        // The seed of the enchanting table stays, as vanilla.
        inventory.experience = Experience {
            enchantment_seed: inventory.experience.enchantment_seed,
            ..Experience::default()
        };
        let mut dropped: Vec<_> = inventory.own.iter_mut().filter_map(Option::take).collect();
        // What has the curse of vanishing is not thrown: it is gone.
        dropped.retain(|stack| !self.vanishes(stack));
        for stack in dropped {
            self.count_drop(player, &stack);
            self.scatter_item(player, stack);
        }
        self.award_at_player(player, death_experience(level, keep, spectator));
        self.show_window(player);
    }

    fn count_death(&mut self, player: EntityId, killer: Option<EntityId>) {
        self.count(player, StatType::Custom, "minecraft:deaths", 1);
        // As vanilla: phantoms start over.
        if let Some(statistics) = self.statistics.get(&player) {
            let mut statistics = statistics.lock();
            statistics.reset(StatType::Custom, "minecraft:time_since_rest");
            statistics.reset(StatType::Custom, "minecraft:time_since_death");
        }
        if let Some(killer) = killer {
            self.count(player, StatType::KilledBy, "minecraft:player", 1);
            self.count(killer, StatType::Killed, "minecraft:player", 1);
            self.count(killer, StatType::Custom, "minecraft:player_kills", 1);
        }
    }

    /// Respawns a player who joins dead: it left from its death screen. It stays dead
    /// while the chunk of its bed or anchor loads, and nobody sees it fall again.
    pub(crate) fn respawn_joined(&mut self, player: EntityId) {
        let died = self.tick.saturating_sub(FALLING_TICKS);
        self.deaths.dead.insert(player, died);
        self.respawn(player);
    }

    /// The client of a dead player asked to come back.
    pub(crate) fn respawn(&mut self, player: EntityId) {
        if !self.deaths.is_dead(player) {
            return;
        }
        let Some(from) = self.members.get(&player).cloned() else {
            return;
        };
        // The chunk of its bed or anchor may have to load first.
        let Some(spot) = self.respawn_spot(player, &from) else {
            return;
        };
        let to = spot.world;
        let Some(row) = self.worlds.row(&to) else {
            return;
        };
        self.deaths.dead.remove(&player);
        self.deaths.revived.insert(player);
        self.melee.forget(player);
        self.portals.forget(player);
        self.bodies.remove(&player);
        let moved = from != to;
        let handle = self.handles.ensure(player);
        if moved {
            self.raise(LEFT, handle, &from, &to);
            self.enter_world(player, &to);
        }
        // The new client and the new body start over; what plugins set stays.
        self.inventory(player).attributes.clear();
        self.keep_max_health(player);
        let living = self.living(player);
        living.health = living.max_health();
        self.place_at_spawn(player);
        if moved {
            self.raise(ENTERED, handle, &to, &from);
        }
        // The client starts without chunks.
        self.streams.remove(&player);
        let info = WorldInfo {
            id: to,
            spawn: row.spawn,
        };
        let revive = PlayerCommand::Revive {
            world: info,
            new_level: moved,
        };
        self.send_command(player, revive);
        // The client builds the level anew, with a clear sky.
        self.weather.shown.remove(&player);
        self.actions.teleported(player);
        if let Some((position, yaw)) = spot.position {
            let rotation = [yaw, 0.0];
            self.apply_client(player, ClientOp::Teleport { position, rotation });
        }
        if let Some(anchor) = spot.depleted {
            self.hear_depleted(player, anchor);
        }
        self.send_vitals(player);
        self.show_difficulty(player);
        let experience = self.experience(player);
        self.send_command(player, PlayerCommand::Experience(experience));
        let selected = self.inventory(player).selected;
        self.send_command(player, PlayerCommand::HeldSlot(selected));
        self.show_window(player);
        if moved {
            self.enter_game_mode(player);
        }
        if self.is_hardcore(&from) {
            self.deaths.put_out(player);
            self.forget_world_mode(player);
            self.apply_client(player, ClientOp::GameMode(GameMode::Spectator));
        }
    }
}
