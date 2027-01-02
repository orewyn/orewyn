//! Death and respawn of players
//! ([ADR-0270](../../../../docs/adr/ADR-0270-death-and-respawn.md)).
//!
//! A dead player stays where it fell, does nothing and takes nothing until its client asks to
//! respawn. Plugins decide both ([ADR-0436](../../../../docs/adr/ADR-0436-plugins-decide-death-and-respawn.md)).

use crate::kernel::item_flow::Cause;
use crate::model::BlockPlace;
use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::game_rules::{
    ENDER_PEARLS_VANISH_ON_DEATH, IMMEDIATE_RESPAWN, KEEP_INVENTORY, SHOW_DEATH_MESSAGES,
};

use crate::model::{CombatCommand, DeathMessage, Effects, Experience, GameMode, PlayerCommand};

use crate::kernel::combat::{
    CombatData, DamageKind, DamageType, Source, death_experience, death_message,
};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod ask;
mod bodies;
mod count;
mod point;
mod respawn;
mod saved;
mod slayer;
mod split;

pub(crate) use ask::DEATH;
pub(crate) use saved::Saving;
pub(crate) use slayer::Slayer;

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
    /// Players with no health left whose death the plugins have yet to decide.
    dying: BTreeMap<EntityId, ask::Dying>,
    /// Dead players whose respawn the plugins decide or decided.
    returning: BTreeMap<EntityId, ask::Returning>,
    /// The effects that dead players had, until their bodies go.
    lingering: BTreeMap<EntityId, Effects>,
    /// Where each player last died.
    last: BTreeMap<EntityId, BlockPlace>,
}

impl Deaths {
    /// Whether the player does and takes nothing: dead, or about to be.
    pub(crate) fn is_dead(&self, player: EntityId) -> bool {
        self.dead.contains_key(&player) || self.dying.contains_key(&player)
    }

    /// Whether the player's death is settled.
    pub(crate) fn has_died(&self, player: EntityId) -> bool {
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
        self.dying.remove(&player);
        self.returning.remove(&player);
        self.lingering.remove(&player);
        self.last.remove(&player);
    }
}

impl State {
    /// Kills a player whose health is gone: what it drops, what everyone is told and its
    /// death screen.
    fn kill(
        &mut self,
        player: EntityId,
        last: Source,
        killer: Option<&Slayer>,
        keep: Option<bool>,
    ) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        self.deaths.dead.insert(player, self.tick);
        self.deaths.fell.push(player);
        self.mark_death(player, &world);
        self.lower_shield(player);
        self.projectiles.lower_bow(player);
        self.end_held_use(player);
        self.end_block_hold(player);
        // A dig and a portal travel end with the player.
        self.blocks.forget(player);
        self.portals.forget(player);
        let rules = self.rules_of(&world);
        // Read before the gear drops.
        let victim = killer.and_then(|_| self.deed_entity(player));
        self.drop_at_death(player, keep.unwrap_or_else(|| rules.bool(KEEP_INVENTORY)));
        if rules.bool(ENDER_PEARLS_VANISH_ON_DEATH) {
            self.vanish_pearls(player);
        }
        self.note_death(player, killer, victim, last);
        // They act when the body goes, which is after the effects end.
        let effects = self.living(player).effects.clone();
        self.deaths.lingering.insert(player, effects);
        self.end_effects(player);
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let Some(kind) = data.damage_type(last.kind) else {
            return;
        };
        let message = message_of(&data, kind, self.shown_name(player), killer);
        tracing::info!(
            "{} died: {} {:?}",
            self.player_name(player),
            message.key,
            message.args
        );
        let shown = rules.bool(SHOW_DEATH_MESSAGES);
        if shown {
            let dead = self.player_name(player);
            let told: Vec<EntityId> = (self.players.values().copied())
                .filter(|&other| self.worlds.tells_death(&dead, &self.player_name(other)))
                .collect();
            for other in told {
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
        let owner = self.roster.entity(uuid::Uuid::from_bytes(tame.owner));
        let Some(owner) = owner.filter(|_| shown) else {
            return;
        };
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let Some(kind) = data.damage_type(kind) else {
            return;
        };
        let killer = self.slayer(killer);
        let message = message_of(&data, kind, self.entity_name(mob), killer.as_ref());
        let told = CombatCommand::Announce(message);
        self.send_command(owner, PlayerCommand::Combat(told));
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
        self.player_flow(player, None, Cause::Death);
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
            self.tell_drop(player, &stack);
            self.scatter_item(player, stack);
        }
        self.award_at_player(player, death_experience(level, keep, spectator));
        self.show_window(player);
    }
}

fn message_of(
    data: &CombatData,
    kind: &DamageType,
    victim: String,
    killer: Option<&Slayer>,
) -> DeathMessage {
    // A killer that was gone before the hit has no name to fill the message of the type
    // with.
    let unnamed = killer.is_some_and(|k| k.name.is_none());
    let generic = data.kind("generic").and_then(|k| data.damage_type(k));
    let kind = match (unnamed, generic) {
        (true, Some(generic)) => generic,
        _ => kind,
    };
    let killer = killer.and_then(|k| k.name.clone());
    death_message(kind, victim, killer)
}
