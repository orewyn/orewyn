//! What becomes of a watched action: its event, and what a decision on it does.

use crate::model::{ClientAction, Hand};

use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{Body, ClientEvent};
use crate::kernel::tick::State;

use super::Queued;

impl State {
    /// The events of the watched actions, in the order the clients did them.
    pub(crate) fn action_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.actions.pending)
            .into_iter()
            .filter_map(|queued| {
                let Queued {
                    player: entity,
                    seq,
                    arrival,
                    action,
                } = queued;
                Some(New {
                    event: action.event()?.to_owned(),
                    world: self.members.get(&entity).cloned().unwrap_or_default(),
                    region: self.parts.region_of(entity).map(|(_, k)| *k),
                    body: Body::Client(ClientEvent {
                        player: self.handles.ensure(entity),
                        seq,
                        arrival,
                        command: match &action {
                            ClientAction::Command(line) => self.command_call(entity, line),
                            ClientAction::SignCommand(c) => {
                                self.sign_command_call(entity, c.sign, &c.line)
                            }
                            _ => None,
                        },
                        target: match action {
                            ClientAction::Attack { target }
                            | ClientAction::UseEntity { target, .. } => {
                                self.hit_target(entity, target)
                            }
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
        self.actions.arrival = e.arrival;
        let applied = self.apply_decided(e);
        self.actions.arrival = None;
        applied
    }

    fn apply_decided(&mut self, e: &ClientEvent) -> Result<(), String> {
        if let ClientAction::Command(line) = &e.action {
            return match self.handles.resolve(e.player) {
                Some(player) => self.run_command(Some(player), line),
                None => Ok(()),
            };
        }
        // Only plugins act on these.
        if only_plugins(&e.action) {
            return Ok(());
        }
        let Some(player) = self.handles.resolve(e.player) else {
            return Ok(());
        };
        // It died while the event waited.
        if self.deaths.is_dead(player) {
            return Ok(());
        }
        if matches!(
            e.action,
            ClientAction::ContainerClick(_)
                | ClientAction::ContainerOpen(_)
                | ClientAction::ContainerCraft(_)
                | ClientAction::ContainerDrag(_)
                | ClientAction::ContainerClose(_)
                | ClientAction::PlaceRecipe(_)
        ) {
            self.screen_action(player, &e.action);
            return Ok(());
        }
        if let ClientAction::VehicleMove(m) = &e.action {
            if self.actions.ride_held.contains_key(&player) {
                return Err("the vehicle is being put back".to_owned());
            }
            self.steer_boat(player, m.to);
            return Ok(());
        }
        if e.action == ClientAction::SwapHands {
            let slot = self.take_queued_slot(e.seq);
            self.swap_hands(player, slot);
            return Ok(());
        }
        if e.action == ClientAction::Swing {
            self.swing(player, Hand::Main);
            return Ok(());
        }
        if let ClientAction::Attack { target } = e.action {
            self.melee_attack(player, target, Some(e.seq));
            return Ok(());
        }
        if let ClientAction::UseEntity { target, hand } = e.action {
            let slot = self.take_queued_slot(e.seq);
            self.use_entity(player, target, hand, slot);
            return Ok(());
        }
        if let ClientAction::UseItem(u) = e.action {
            self.raise_shield(player, u.hand);
        }
        let ClientAction::Move(m) = e.action else {
            return self.block_action(player, Some(e.seq), &e.action);
        };
        if self.actions.held.contains_key(&player) {
            return Err("the player is being set back".to_owned());
        }
        if self.cameras.contains_key(&player) {
            return Err("the player views through an entity".to_owned());
        }
        self.checked_move(player, &m).map_err(str::to_owned)
    }

    /// A cancelled move sets the client back to where the kernel has it.
    pub(crate) fn cancel_action(&mut self, e: &ClientEvent) {
        // A cancel only keeps these from the plugins.
        if only_plugins(&e.action) {
            return;
        }
        let Some(player) = self.handles.resolve(e.player) else {
            return;
        };
        if matches!(
            e.action,
            ClientAction::SwapHands | ClientAction::UseEntity { .. }
        ) {
            self.take_queued_slot(e.seq);
        }
        // The client moved the items on its own: it gets the true ones back.
        if matches!(
            e.action,
            ClientAction::ContainerClick(_)
                | ClientAction::ContainerCraft(_)
                | ClientAction::ContainerDrag(_)
                | ClientAction::PlaceRecipe(_)
                | ClientAction::SwapHands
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
        if matches!(e.action, ClientAction::VehicleMove(_)) {
            self.put_vehicle_back(player);
            return;
        }
        if !matches!(e.action, ClientAction::Move(_)) {
            self.refuse_block_action(player, e.seq, &e.action);
            return;
        }
        if self.actions.held.contains_key(&player) || self.cameras.contains_key(&player) {
            return;
        }
        self.set_back(player);
    }
}

/// Whether nothing of the instance itself follows from an action.
fn only_plugins(action: &ClientAction) -> bool {
    matches!(
        action,
        ClientAction::SignCommand(_) | ClientAction::CustomClick(_)
    )
}
