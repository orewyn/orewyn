//! What a connected client says about its player.

use crate::model::ClientChange;

use crate::kernel::events::wire::WakeReason;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// A change that the client told the edge about.
    pub(super) fn apply_change(&mut self, entity: EntityId, change: ClientChange) {
        match change {
            ClientChange::Latency(ms) => {
                self.worlds.set_client(entity, |r| r.latency = Some(ms));
            }
            ClientChange::Info(info) => self.worlds.set_client(entity, |r| r.info = info),
            ClientChange::Flying(f) => self.worlds.set_client(entity, |r| {
                r.abilities.flying = f && r.abilities.may_fly;
            }),
            ClientChange::Sneaking(on) => self.body(entity).stance.sneaking = on,
            ClientChange::Sprinting(on) => self.body(entity).stance.sprinting = on,
            ClientChange::LeftBed => self.get_up(entity, WakeReason::Asked),
            // As vanilla: the client asks, and only an elytra makes it glide.
            ClientChange::Gliding => {
                let glides = self.can_glide(entity);
                self.body(entity).stance.gliding = glides;
                if !glides {
                    self.resend_stance(entity);
                }
            }
        }
    }

    pub(crate) fn body(&mut self, entity: EntityId) -> &mut crate::kernel::tracking::Body {
        self.bodies.entry(entity).or_default()
    }
}
