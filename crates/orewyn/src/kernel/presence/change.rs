//! What a connected client says about its player.

use crate::model::ClientChange;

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
                self.report(entity, Change::Settings);
            }
            ClientChange::Flying(f) => self.ask_flight(entity, f),
            ClientChange::Sneaking(on) => {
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
        }
    }

    pub(crate) fn body(&mut self, entity: EntityId) -> &mut crate::kernel::tracking::Body {
        self.bodies.entry(entity).or_default()
    }
}
