//! What a connected client says about its player.

use crate::model::{ClientChange, DismountReason};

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
            ClientChange::Sneaking(on) => {
                if on {
                    self.get_off(entity, DismountReason::Sneak);
                }
                if std::mem::replace(&mut self.body(entity).stance.sneaking, on) != on {
                    self.report(entity, Change::Sneak(on));
                }
            }
            ClientChange::Sprinting(on) => {
                if std::mem::replace(&mut self.body(entity).stance.sprinting, on) != on {
                    self.report(entity, Change::Sprint(on));
                }
            }
            ClientChange::LeftBed => self.get_up(entity, WakeReason::Asked),
            ClientChange::Gliding => self.ask_glide(entity),
            ClientChange::Paddling { left, right } => self.paddle_boat(entity, [left, right]),
            ClientChange::VehicleInventory => self.open_vehicle_inventory(entity),
            ClientChange::Pushing(on) => self.body(entity).pushing = on,
            ClientChange::RidingJump(charged) => self.dash(entity, charged),
        }
    }

    pub(crate) fn body(&mut self, entity: EntityId) -> &mut crate::kernel::tracking::Body {
        self.bodies.entry(entity).or_default()
    }
}
