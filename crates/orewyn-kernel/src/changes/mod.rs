//! What plugins hear and decide of a player's changes: the toggles, jumps, settings, pushes,
//! teleports and game modes ([ADR-0360](../../../../docs/adr/ADR-0360-player-change-events.md)). What no
//! plugin watches happens at once. What one watches and can refuse waits for the next tick, so a
//! cancel has nothing to undo but what the client did on its own.

use crate::model::{CombatCommand, GameMode, PlayerCommand};

use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::wire::{Body, Change, ChangeCall, ModeCause, TeleportCause};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

mod moves;

/// The push that a command gives the player's own client, if it gives one. Every command
/// passes `send_command`, which reports it, so no sender of a push can forget to.
pub(crate) const fn pushed(command: &PlayerCommand) -> Option<Change> {
    let (velocity, adds) = match *command {
        PlayerCommand::Combat(CombatCommand::Velocity(velocity)) => (velocity, false),
        PlayerCommand::Combat(CombatCommand::Impulse(velocity)) => (velocity, true),
        _ => return None,
    };
    Some(Change::Push { velocity, adds })
}

/// What waits for its event, in the order it happened.
pub(crate) type Changes = Vec<(EntityId, Change)>;

impl State {
    /// Raises the event of a change, if a plugin watches it.
    pub(crate) fn report(&mut self, player: EntityId, change: Change) {
        if self.watched(change.event()) {
            self.changes.push((player, change));
        }
    }

    /// The client asks to start or stop flying.
    pub(crate) fn ask_flight(&mut self, player: EntityId, flying: bool) {
        let Some(row) = self.worlds.client_of(player) else {
            return;
        };
        let to = flying && row.abilities.may_fly;
        // What waits already counts: a client may tap twice within a tick.
        let waiting = self.changes.iter().rev().find_map(|(p, c)| match c {
            Change::Flight(f) if *p == player => Some(*f),
            _ => None,
        });
        if to == waiting.unwrap_or(row.abilities.flying) {
            return;
        }
        if self.watched(Change::Flight(to).event()) {
            self.changes.push((player, Change::Flight(to)));
        } else {
            self.worlds.set_client(player, |r| r.abilities.flying = to);
        }
    }

    /// As vanilla: the client asks, and only an elytra makes it glide.
    pub(crate) fn ask_glide(&mut self, player: EntityId) {
        if !self.can_glide(player) {
            self.body(player).stance.gliding = false;
            self.resend_stance(player);
            return;
        }
        let change = Change::Glide(true);
        let waiting = self.changes.contains(&(player, change.clone()));
        if self.body(player).stance.gliding || waiting {
            return;
        }
        if self.watched(change.event()) {
            self.changes.push((player, change));
        } else {
            self.body(player).stance.gliding = true;
        }
    }

    /// The events of what waits.
    pub(crate) fn change_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.changes)
            .into_iter()
            .filter_map(|(player, change)| {
                let world = self.members.get(&player)?.clone();
                Some(New {
                    event: change.event().into(),
                    body: Body::Change(ChangeCall {
                        player: self.handles.ensure(player),
                        change,
                    }),
                    world: self.world_names.share(&world),
                    reply: None,
                })
            })
            .collect()
    }

    /// Does what nothing cancelled, if it still can be done.
    pub(crate) fn apply_change_call(&mut self, world: &str, call: &ChangeCall) -> Applied {
        if call.change.happened() {
            return Applied::Ok(Vec::new());
        }
        // A teleport may arrive in another world; a change of world drops the ones it overtakes.
        let any_world = matches!(call.change, Change::Teleport(_));
        let player = self
            .handles
            .resolve(call.player)
            .filter(|p| any_world || self.members.get(p).is_some_and(|w| w == world));
        let Some(player) = player else {
            return Applied::Refused("the player left the world".to_owned());
        };
        match &call.change {
            Change::Flight(flying) => {
                let may = self
                    .worlds
                    .client_of(player)
                    .is_some_and(|c| c.abilities.may_fly);
                if *flying && !may {
                    self.tell_abilities(player);
                    return Applied::Refused("the player may not fly".to_owned());
                }
                self.worlds
                    .set_client(player, |r| r.abilities.flying = *flying);
                // Abilities that were due may have gone out while this waited.
                self.tell_abilities(player);
            }
            Change::Glide(_) => {
                if !self.can_glide(player) {
                    self.resend_stance(player);
                    return Applied::Refused("nothing to glide with".to_owned());
                }
                self.body(player).stance.gliding = true;
            }
            Change::Teleport(to) => {
                let left = to.cause == TeleportCause::EnderPearl
                    && self.members.get(&player) != Some(&to.world);
                let watches = to.cause != TeleportCause::SpectatorMenu
                    || self.game_mode(player) == GameMode::Spectator;
                if left
                    || !watches
                    || self.deaths.is_dead(player)
                    || self.worlds.row(&to.world).is_none()
                {
                    return Applied::Refused("the player cannot be moved there".to_owned());
                }
                self.teleport_now(player, to);
            }
            Change::GameMode {
                to, cause, then, ..
            } => {
                if *cause == ModeCause::World && self.deaths.is_out(player) {
                    return Applied::Refused("the player is out".to_owned());
                }
                self.apply_client(player, ClientOp::GameMode(*to));
                if let Some(abilities) = then {
                    self.apply_client(player, ClientOp::Abilities(*abilities));
                }
            }
            Change::Input(_)
            | Change::Sneak(_)
            | Change::Sprint(_)
            | Change::Jump
            | Change::Mount(_)
            | Change::Dismount(..)
            | Change::SpectateStart(_)
            | Change::SpectateEnd(..)
            | Change::Settings
            | Change::Push { .. } => {}
        }
        Applied::Ok(Vec::new())
    }

    /// A refused flight or glide: the client did it on its own, so it is told the truth.
    pub(crate) fn cancel_change(&mut self, call: &ChangeCall) {
        let Some(player) = self.handles.resolve(call.player) else {
            return;
        };
        match call.change {
            Change::GameMode {
                then: Some(abilities),
                ..
            } => self.apply_client(player, ClientOp::Abilities(abilities)),
            Change::Flight(_) => self.tell_abilities(player),
            Change::Glide(true) => self.resend_stance(player),
            _ => {}
        }
    }

    fn tell_abilities(&mut self, player: EntityId) {
        if let Some(row) = self.worlds.client_of(player) {
            self.send_command(player, PlayerCommand::Abilities(row.abilities));
        }
    }
}
