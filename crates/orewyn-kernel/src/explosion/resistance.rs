//! How much of the push of an explosion vanilla's `explosion_knockback_resistance` leaves,
//! which Blast Protection raises.

use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{AttributeKind, AttributesRead};

impl State {
    /// The share of a push that moves this player.
    pub(super) fn player_push_share(&self, player: EntityId) -> f64 {
        share(&self.player_attributes(player))
    }

    /// The same for a mob. What has no life has nothing on its attributes.
    pub(super) fn mob_push_share(&self, e: &Entity) -> f64 {
        if e.living.is_none() {
            return 1.0;
        }
        let bases = |a: &AttributeKind| e.bases.get(a.name).copied().or(Some(a.default));
        let mut read = AttributesRead::new(e.modifiers.clone(), bases);
        read.worn = self.mob_worn(e);
        share(&read)
    }
}

fn share(read: &AttributesRead) -> f64 {
    let resistance = AttributeKind::named("explosion_knockback_resistance");
    1.0 - resistance.and_then(|a| read.value(a)).unwrap_or_default()
}
