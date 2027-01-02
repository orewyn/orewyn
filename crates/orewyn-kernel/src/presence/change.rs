//! What a connected client says about its player.

use crate::model::{ClientChange, DismountReason, HeldKeys};

use crate::kernel::events::wire::{Change, WakeReason};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// A change that the client told the edge about.
    pub(super) fn apply_change(&mut self, entity: EntityId, change: ClientChange) {
        match change {
            ClientChange::Latency(ms) => {
                self.worlds.set_client(entity, |r| r.latency = Some(ms));
            }
            ClientChange::Info(info) => {
                self.worlds.set_client(entity, |r| r.info = info);
                self.settle_view(entity);
                self.report(entity, Change::Settings);
            }
            ClientChange::Flying(f) => self.ask_flight(entity, f),
            ClientChange::Keys(keys) => self.hold_keys(entity, keys),
            ClientChange::Sprinting(on) => {
                if std::mem::replace(&mut self.body(entity).stance.sprinting, on) != on {
                    self.report(entity, Change::Sprint(on));
                }
            }
            ClientChange::LeftBed => self.get_up(entity, WakeReason::Asked),
            ClientChange::Gliding => self.ask_glide(entity),
            ClientChange::Paddling { left, right } => self.paddle_boat(entity, [left, right]),
            ClientChange::VehicleInventory => self.open_vehicle_inventory(entity),
            ClientChange::RidingJump(charged) => self.dash(entity, charged),
        }
    }

    /// Sneak leaves a vehicle, and forward is what a rider pushes a sitting mount with.
    fn hold_keys(&mut self, entity: EntityId, keys: HeldKeys) {
        if keys.sneak {
            self.get_off(entity, DismountReason::Sneak);
        }
        self.body(entity).pushing = keys.forward;
        if std::mem::replace(&mut self.body(entity).stance.sneaking, keys.sneak) != keys.sneak {
            self.report(entity, Change::Sneak(keys.sneak));
        }
        if self.worlds.with_row(entity, |r| r.keys != keys) == Some(true) {
            self.worlds.set_client(entity, |r| r.keys = keys);
            self.report(entity, Change::Input(keys));
        }
    }

    pub(crate) fn body(&mut self, entity: EntityId) -> &mut crate::kernel::tracking::Body {
        self.bodies.entry(entity).or_default()
    }
}
