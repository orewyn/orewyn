//! What plugins read of each player's body, as of the start of the tick.

use crate::kernel::tick::State;
use crate::model::Stance;

impl State {
    /// Lets plugins read what each player's body does and how it is.
    pub(super) fn publish_stances(&self) {
        for (&entity, body) in &self.bodies {
            let Some(row) = self.worlds.client_of(entity) else {
                continue;
            };
            let vitals = self.vitals_of(entity);
            let stance = Stance {
                using_item: self.uses_item(entity),
                ..body.stance
            };
            if row.stance != stance || row.vitals != vitals {
                self.worlds.set_client(entity, |row| {
                    row.stance = stance;
                    row.vitals = vitals;
                });
            }
        }
    }
}
