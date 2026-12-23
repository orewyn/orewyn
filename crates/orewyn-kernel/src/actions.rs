//! Client actions: what the edge queued since the last tick becomes events,
//! and a cancelled move becomes a setback
//! ([ADR 0132](../../../docs/adr/0132-client-events.md)).

use std::collections::BTreeMap;

use orewyn_model::{ClientAction, Input, Movement};

use crate::blocks::uses_item;
use crate::events::chain::New;
use crate::events::wire::{Body, ClientEvent};
use crate::store::EntityId;
use crate::tick::State;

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
            if matches!(a.action, ClientAction::Move(_)) && self.actions.held.contains_key(&player)
            {
                continue;
            }
            if self.item_action(player, &a.action) {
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
                self.actions.seq += 1;
                self.queued_hand(player, self.actions.seq, &action);
                self.actions
                    .pending
                    .push((player, self.actions.seq, action));
            } else if matches!(action, ClientAction::Dig(_)) || uses_item(&action) {
                // The reach check needs the position of the moves before the action.
                if let Some(m) = last.remove(&player) {
                    self.apply_movement(player, &m);
                }
                let _ = self.block_action(player, None, &action);
            } else if let ClientAction::ContainerClick(click) = action {
                if let Some(m) = last.remove(&player) {
                    self.apply_movement(player, &m);
                }
                self.container_click(player, click);
            } else if let ClientAction::Move(m) = action {
                if self.physics_of(player).is_some() {
                    // Each packet is checked on its own, in order. A refusal
                    // holds the player, so the moves behind it are dropped.
                    if let Err(why) = self.checked_move(player, &m) {
                        tracing::debug!("a move was refused: {why}");
                    }
                    continue;
                }
                let m = last.get(&player).map_or(m, |p| merged(*p, m));
                last.insert(player, m);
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

    /// Sets the position of a player after one of its moves.
    pub(crate) fn apply_movement(&mut self, player: EntityId, m: &Movement) {
        let body = self.body(player);
        body.on_ground = m.on_ground;
        // Landing ends a glide.
        let landed = m.on_ground && body.stance.gliding;
        body.stance.gliding &= !m.on_ground;
        if let Some(old) = self.parts.positions.get(&player).copied() {
            self.set_position(player, old.moved(m.position, m.rotation));
        }
        if landed {
            self.resend_stance(player);
        }
    }

    /// The events of the watched actions, in the order the clients did them.
    pub(crate) fn action_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.actions.pending)
            .into_iter()
            .filter_map(|(entity, seq, action)| {
                Some(New {
                    event: action.event()?.to_owned(),
                    world: self.members.get(&entity).cloned().unwrap_or_default(),
                    region: self.parts.region_of(entity).map(|(_, k)| *k),
                    body: Body::Client(ClientEvent {
                        player: self.handles.ensure(entity),
                        seq,
                        command: match &action {
                            ClientAction::Command(line) => self.command_call(entity, line),
                            _ => None,
                        },
                        action,
                    }),
                    reply: None,
                })
            })
            .collect()
    }

    /// Applies an action whose event nobody cancelled. A move behind a
    /// cancelled one is refused: the client did it from the refused position.
    pub(crate) fn apply_action(&mut self, e: &ClientEvent) -> Result<(), String> {
        if let ClientAction::Command(line) = &e.action {
            return match self.handles.resolve(e.player) {
                Some(player) => self.run_command(Some(player), line),
                None => Ok(()),
            };
        }
        let Some(player) = self.handles.resolve(e.player) else {
            return Ok(());
        };
        if matches!(
            e.action,
            ClientAction::ContainerClick(_)
                | ClientAction::ContainerOpen(_)
                | ClientAction::ContainerCraft(_)
                | ClientAction::ContainerDrag(_)
                | ClientAction::ContainerClose(_)
        ) {
            self.screen_action(player, &e.action);
            return Ok(());
        }
        let ClientAction::Move(m) = e.action else {
            return self.block_action(player, Some(e.seq), &e.action);
        };
        if self.actions.held.contains_key(&player) {
            return Err("the player is being set back".to_owned());
        }
        self.checked_move(player, &m).map_err(str::to_owned)
    }

    /// A cancelled move sets the client back to where the kernel has it.
    pub(crate) fn cancel_action(&mut self, e: &ClientEvent) {
        let Some(player) = self.handles.resolve(e.player) else {
            return;
        };
        // The client moved the items on its own: it gets the true ones back.
        if matches!(
            e.action,
            ClientAction::ContainerClick(_)
                | ClientAction::ContainerCraft(_)
                | ClientAction::ContainerDrag(_)
        ) {
            self.show_window(player);
            return;
        }
        // A screen that stays shut changes nothing that the client did on its own.
        if matches!(
            e.action,
            ClientAction::ContainerOpen(_) | ClientAction::ContainerClose(_)
        ) {
            return;
        }
        if !matches!(e.action, ClientAction::Move(_)) {
            self.refuse_block_action(player, e.seq, &e.action);
            return;
        }
        if self.actions.held.contains_key(&player) {
            return;
        }
        self.set_back(player);
    }
}
