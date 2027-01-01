//! What becomes of a watched action: its event, and what a decision on it does.

use std::collections::BTreeMap;

use crate::kernel::EntityId;
use crate::model::{ClientAction, Hand};

use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{Body, ClientEvent};
use crate::kernel::tick::State;

use super::Queued;

impl State {
    /// The events of the watched actions, in the order the clients did them.
    pub(crate) fn action_events(&mut self) -> Vec<New> {
        let pending = std::mem::take(&mut self.actions.pending);
        // The slot that is selected once the actions before have applied.
        let mut switched = BTreeMap::new();
        let clicks: Vec<_> = pending
            .iter()
            .map(|q| {
                if let ClientAction::HeldSlot(slot) = q.action {
                    switched.insert(q.player, slot);
                }
                self.click_facts(q, switched.get(&q.player).copied())
            })
            .collect();
        pending
            .into_iter()
            .zip(clicks)
            .filter_map(|(queued, click)| {
                let Queued {
                    player: entity,
                    seq,
                    arrival,
                    action,
                } = queued;
                Some(New {
                    event: action.event()?.to_owned(),
                    world: self.members.get(&entity).cloned().unwrap_or_default(),
                    body: Body::Client(ClientEvent {
                        player: self.handles.ensure(entity),
                        seq,
                        arrival,
                        command: match &action {
                            ClientAction::Command(typed) => self.typed_call(entity, typed),
                            ClientAction::SignCommand(c) => {
                                self.sign_command_call(entity, c.sign, &c.line)
                            }
                            _ => None,
                        }
                        .map(Box::new),
                        target: match action {
                            ClientAction::Attack { target, .. }
                            | ClientAction::UseEntity { target, .. } => {
                                self.hit_target(entity, target)
                            }
                            _ => None,
                        },
                        action,
                        click,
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

    fn drive_vehicle(
        &mut self,
        player: EntityId,
        to: crate::model::Steering,
    ) -> Result<(), String> {
        if self.actions.ride_held.contains_key(&player) {
            return Err("the vehicle is being put back".to_owned());
        }
        self.steer_vehicle(player, to);
        Ok(())
    }

    fn apply_decided(&mut self, e: &ClientEvent) -> Result<(), String> {
        if let ClientAction::HeldSlot(slot) = e.action {
            if let Some(player) = self.handles.resolve(e.player) {
                self.inventory(player).selected = slot.min(8);
                self.slot_answered(player, false);
            }
            return Ok(());
        }
        if let ClientAction::Command(typed) = &e.action {
            return match self.handles.resolve(e.player) {
                Some(player) => self.run_typed(Some(player), typed),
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
        match &e.action {
            ClientAction::ContainerClick(_)
            | ClientAction::ContainerOpen(_)
            | ClientAction::ContainerCraft(_)
            | ClientAction::ContainerDrag(_)
            | ClientAction::ContainerClose(_)
            | ClientAction::PlaceRecipe(_) => self.screen_action(player, &e.action),
            ClientAction::VehicleMove(m) => return self.drive_vehicle(player, m.to),
            ClientAction::SwapHands => {
                let slot = self.take_queued_slot(e.seq);
                self.swap_hands(player, slot);
            }
            ClientAction::Swing => self.swing(player, Hand::Main),
            ClientAction::Attack { target, head } => {
                self.melee_attack(player, (*target, *head), Some(e.seq));
            }
            &ClientAction::UseEntity {
                target,
                hand,
                height,
            } => {
                let slot = self.take_queued_slot(e.seq);
                self.use_entity(player, target, (hand, height), slot);
            }
            ClientAction::UseItem(u) => {
                if e.click.as_ref().is_some_and(|c| c.after_click)
                    && self.actions.click_refused(player, u.hand)
                {
                    self.refuse_block_action(player, e.seq, &e.action);
                    return Err("the click that it belongs to was refused".to_owned());
                }
                self.raise_shield(player, u.hand);
                return self.block_action(player, Some(e.seq), &e.action);
            }
            ClientAction::Move(m) => {
                if self.actions.held.contains_key(&player) {
                    return Err("the player is being set back".to_owned());
                }
                if self.cameras.contains_key(&player) {
                    return Err("the player views through an entity".to_owned());
                }
                return self.checked_move(player, m).map_err(str::to_owned);
            }
            _ => return self.block_action(player, Some(e.seq), &e.action),
        }
        Ok(())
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
        if matches!(e.action, ClientAction::HeldSlot(_)) {
            self.slot_answered(player, true);
            return;
        }
        if let ClientAction::UseOnBlock(u) = e.action {
            self.actions.refuse_click(player, u.hand);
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
        ClientAction::SignCommand(_)
            | ClientAction::CustomClick(_)
            | ClientAction::SetCommand(_)
            | ClientAction::MenuText(_)
            | ClientAction::DialogAnswer(_)
            | ClientAction::SignAnswer(_)
    )
}
