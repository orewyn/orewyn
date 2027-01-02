//! The teleports and game modes that wait for their events, and what overtakes them.

use crate::model::{Abilities, GameMode, SoundCategory};

use crate::kernel::events::wire::{Change, ModeCause, Teleport, TeleportCause};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

impl State {
    /// Teleports a player, after its event if a plugin watches teleports.
    pub(crate) fn ask_teleport(&mut self, player: EntityId, to: Teleport) {
        let change = Change::Teleport(to);
        if self.clients.contains_key(&player) && self.watched(change.event()) {
            self.changes.push((player, change));
        } else if let Change::Teleport(to) = change {
            self.teleport_now(player, &to);
        }
    }

    pub(super) fn teleport_now(&mut self, player: EntityId, to: &Teleport) {
        match to.cause {
            TeleportCause::Command => {
                // As in vanilla it gets off what it rides.
                self.entities.part(player, &to.world);
                self.move_to(player, &to.world, to.position, to.rotation);
            }
            TeleportCause::Plugin if to.moves => {
                if to.seamless {
                    // `move_to` then finds the player in that world and only places them.
                    self.change_world(player, &to.world, true);
                }
                self.move_to(player, &to.world, to.position, to.rotation);
                self.portals.rest(player);
            }
            TeleportCause::SpectatorMenu => {
                self.move_spectator(player, &to.world, to.position, to.rotation);
            }
            TeleportCause::Plugin => {
                self.place(player, to);
                self.portals.rest(player);
            }
            TeleportCause::EnderPearl => {
                self.place(player, to);
                self.pearl_landed(player);
                self.sound_near(
                    &to.world,
                    to.position,
                    "entity.player.teleport",
                    SoundCategory::Player,
                    (1.0, 1.0),
                );
            }
        }
    }

    /// Moves a player within the world they are in, which respawns nobody.
    fn place(&mut self, player: EntityId, to: &Teleport) {
        let op = ClientOp::Teleport {
            position: to.position,
            rotation: to.rotation,
        };
        self.apply_client(player, op);
    }

    /// The mode of the last game mode change that waits.
    fn waiting_mode(&mut self, player: EntityId) -> Option<&mut Change> {
        self.changes
            .iter_mut()
            .rev()
            .find(|(p, c)| *p == player && matches!(c, Change::GameMode { .. }))
            .map(|(_, c)| c)
    }

    /// Changes a game mode, after its event if a plugin watches them.
    pub(crate) fn ask_game_mode(&mut self, player: EntityId, to: GameMode, cause: ModeCause) {
        let waiting = match self.waiting_mode(player) {
            Some(Change::GameMode { to, .. }) => Some(*to),
            _ => None,
        };
        let from = waiting.or_else(|| self.worlds.with_row(player, |c| c.mode));
        match from {
            Some(from) if from != to && self.watched("orewyn:player/game-mode") => {
                let change = Change::GameMode {
                    from,
                    to,
                    cause,
                    then: None,
                };
                self.changes.push((player, change));
            }
            // It already waits.
            _ if waiting.is_some() => {}
            _ => self.apply_client(player, ClientOp::GameMode(to)),
        }
    }

    /// Sets abilities, after the game mode that waits, which would otherwise undo them.
    pub(crate) fn ask_abilities(&mut self, player: EntityId, abilities: Abilities) {
        match self.waiting_mode(player) {
            Some(Change::GameMode { then, .. }) => *then = Some(abilities),
            _ => self.apply_client(player, ClientOp::Abilities(abilities)),
        }
    }

    /// Drops what a change of world overtakes: the teleports that wait, and the game mode that
    /// the old world asked for.
    pub(crate) fn overtake_changes(&mut self, player: EntityId) {
        self.changes
            .retain(|(p, c)| *p != player || !matches!(c, Change::Teleport(_)));
        self.forget_world_mode(player);
    }

    /// Forgets the game mode that a world asked for, when something else decides the mode.
    pub(crate) fn forget_world_mode(&mut self, player: EntityId) {
        self.changes.retain(|(p, c)| {
            *p != player
                || !matches!(
                    c,
                    Change::GameMode {
                        cause: ModeCause::World,
                        ..
                    }
                )
        });
    }
}
