//! Client actions: what the edge queued since the last tick becomes events,
//! and a cancelled move becomes a setback
//! ([ADR 0132](../../../docs/adr/0132-client-events.md)).

use std::collections::BTreeMap;

use crate::kernel::statistics::movement::Step;
use crate::model::{ClientAction, Hand, Input, Movement};

use crate::kernel::blocks::uses_item;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod outcome;

/// What the kernel keeps about the actions of clients.
#[derive(Debug, Default)]
pub(crate) struct Actions {
    /// Actions that raise their events in this tick.
    pending: Vec<(EntityId, u64, ClientAction)>,
    /// The sequence number of the last action.
    seq: u64,
    /// Teleports ordered for each player.
    ordered: BTreeMap<EntityId, u32>,
    /// Players whose moves do not count until the client confirms a teleport.
    held: BTreeMap<EntityId, u32>,
}

impl Actions {
    /// A teleport goes to the client: its moves do not count until it
    /// confirms. `ponytail:` a teleport dropped by a full command queue holds
    /// the player until the next one; upgrade path: resend it.
    pub(crate) fn teleported(&mut self, player: EntityId) {
        let n = self.ordered.entry(player).or_default();
        *n += 1;
        self.held.insert(player, *n);
    }

    pub(crate) fn confirmed(&mut self, player: EntityId, n: u32) {
        if self.held.get(&player) == Some(&n) {
            self.held.remove(&player);
        }
    }

    pub(crate) fn forget(&mut self, player: EntityId) {
        self.ordered.remove(&player);
        self.held.remove(&player);
    }
}

fn merged(before: Movement, after: Movement) -> Movement {
    Movement {
        position: after.position.or(before.position),
        rotation: after.rotation.or(before.rotation),
        ..after
    }
}

impl State {
    /// Whether a plugin subscribes to an event. An action that nobody
    /// watches costs no event. World and region copies may not exist yet in
    /// the tick of a join, so their plugins count too.
    pub(crate) fn watched(&self, event: &str) -> bool {
        self.slots
            .iter()
            .filter(|s| s.on)
            .map(|s| &s.manifest)
            .chain(self.world_plugins.iter().map(|w| &w.manifest))
            .any(|m| m.events.contains_key(event))
    }

    /// Takes the queued actions. Moves that nobody watches apply at once, the
    /// last position of a player in a tick wins, and what a packet leaves out
    /// stays. Watched actions raise events in this tick.
    pub(crate) fn apply_actions(&mut self) {
        let mut last: BTreeMap<EntityId, Movement> = BTreeMap::new();
        let mut watched: BTreeMap<&str, bool> = BTreeMap::new();
        for a in self.events.drain_actions() {
            let Some(player) = self.players.get(&a.uuid).copied() else {
                continue;
            };
            self.note(|| Input::Acted(a.clone()));
            if let ClientAction::Confirmed(n) = a.action {
                self.actions.confirmed(player, n);
                continue;
            }
            if let ClientAction::Suggest { id, line } = &a.action {
                self.suggest(player, *id, line);
                continue;
            }
            if matches!(a.action, ClientAction::Move(_)) && self.ignores_moves(player) {
                continue;
            }
            if self.item_action(player, &a.action) {
                continue;
            }
            if let ClientAction::PickBlock { pos, data } = a.action {
                // The reach check needs the position of the moves before the action.
                self.catch_up(&mut last, player);
                self.pick_block(player, pos, data);
                continue;
            }
            if self.spectator_action(player, &mut last, &a.action) {
                continue;
            }
            if matches!(a.action, ClientAction::RequestStatistics) {
                // The distances include the moves before the request.
                self.catch_up(&mut last, player);
                self.send_statistics(player);
                continue;
            }
            let mut action = a.action;
            if let ClientAction::ContainerClick(click) = &mut action {
                click.block = self.open_block(player, click.window);
            }
            let Some(event) = action.event() else {
                continue;
            };
            let seen = *watched.entry(event).or_insert_with(|| self.watched(event));
            if seen {
                self.queue_watched(player, action, &mut last);
            } else if matches!(action, ClientAction::Dig(_)) || uses_item(&action) {
                // The reach check needs the position of the moves before the action.
                self.catch_up(&mut last, player);
                if let ClientAction::UseItem(u) = action {
                    self.raise_shield(player, u.hand);
                }
                let _ = self.block_action(player, None, &action);
            } else if let ClientAction::ContainerClick(click) = action {
                self.catch_up(&mut last, player);
                self.container_click(player, click);
            } else if let ClientAction::Move(m) = action {
                let checked = self.physics_of(player).is_some()
                    || m.position.is_some_and(|to| self.leaves_border(player, to));
                if checked {
                    // Each packet is checked on its own, in order. A refusal
                    // holds the player, so the moves behind it are dropped.
                    self.catch_up(&mut last, player);
                    if let Err(why) = self.checked_move(player, &m) {
                        tracing::debug!("a move was refused: {why}");
                    }
                    continue;
                }
                let m = last.get(&player).map_or(m, |p| merged(*p, m));
                last.insert(player, m);
            } else if let ClientAction::Attack { target } = action {
                self.catch_up(&mut last, player);
                self.melee_attack(player, target, None);
            } else if action == ClientAction::Swing {
                self.swing(player, Hand::Main);
            } else if let ClientAction::Chat(message) = action {
                self.chat_now(player, &message);
            } else if let ClientAction::Command(line) = action {
                // The sender has been told why a command did not run.
                let _ = self.run_command(Some(player), &line);
            }
        }
        for (player, m) in last {
            self.apply_movement(player, &m);
        }
    }

    /// Queues an action that a plugin watches, to be decided in this tick.
    fn queue_watched(
        &mut self,
        player: EntityId,
        action: ClientAction,
        last: &mut BTreeMap<EntityId, Movement>,
    ) {
        self.actions.seq += 1;
        self.queued_hand(player, self.actions.seq, &action);
        if matches!(action, ClientAction::Attack { .. }) {
            self.catch_up(last, player);
            self.queued_attack(player, self.actions.seq);
        }
        self.actions
            .pending
            .push((player, self.actions.seq, action));
    }

    /// Queues an event that the kernel itself raises for a container screen, if a plugin
    /// watches it. It is decided in the next tick, or in this one for an action of a client
    /// that raised no event.
    pub(crate) fn raise_screen(&mut self, player: EntityId, action: ClientAction) -> bool {
        if !action.event().is_some_and(|event| self.watched(event)) {
            return false;
        }
        self.actions.seq += 1;
        self.actions
            .pending
            .push((player, self.actions.seq, action));
        true
    }

    /// The click and the menu pick of a spectator. Neither raises an event.
    fn spectator_action(
        &mut self,
        player: EntityId,
        last: &mut BTreeMap<EntityId, Movement>,
        action: &ClientAction,
    ) -> bool {
        match *action {
            ClientAction::Spectate(target) => {
                // The reach check needs the position of the moves before the click.
                self.catch_up(last, player);
                self.pick_camera(player, target);
            }
            ClientAction::TeleportToEntity(target) => {
                // The moves before the teleport do not undo it.
                last.remove(&player);
                self.teleport_to_entity(player, target);
            }
            _ => return false,
        }
        true
    }

    /// A player that is being set back, or views through an entity, does not move itself.
    fn ignores_moves(&self, player: EntityId) -> bool {
        self.actions.held.contains_key(&player) || self.cameras.contains_key(&player)
    }

    /// Applies the merged move of a player before what depends on its position.
    fn catch_up(&mut self, last: &mut BTreeMap<EntityId, Movement>, player: EntityId) {
        if let Some(m) = last.remove(&player) {
            self.apply_movement(player, &m);
        }
    }

    /// Sets the position of a player after one of its moves.
    pub(crate) fn apply_movement(&mut self, player: EntityId, m: &Movement) {
        let body = self.body(player);
        let (stance, was_on_ground) = (body.stance, body.on_ground);
        body.on_ground = m.on_ground;
        // Landing ends a glide.
        let landed = m.on_ground && body.stance.gliding;
        body.stance.gliding &= !m.on_ground;
        if let Some(old) = self.parts.positions.get(&player).copied() {
            let new = old.moved(m.position, m.rotation);
            self.set_position(player, new);
            self.melee_moved(player, old.block(), new.block(), m.on_ground);
            self.count_move(
                player,
                &Step {
                    from: old,
                    to: new,
                    stance,
                    was_on_ground,
                    on_ground: m.on_ground,
                },
            );
        }
        if landed {
            self.resend_stance(player);
        }
    }
}
