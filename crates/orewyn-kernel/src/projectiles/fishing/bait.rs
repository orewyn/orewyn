//! What plugins read of a line, and the bite that they put on it
//! ([ADR-0583](../../../../../docs/adr/ADR-0583-plugins-run-fishing.md)).

use super::bite::dip;
use super::{Bobber, LURE, water};
use crate::kernel::drops::block_of;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Baited, FishingLine};

impl State {
    /// Publishes the line of a player for plugins.
    pub(super) fn show_line(&mut self, player: EntityId, bobber: Option<&Bobber>) {
        let line = bobber.and_then(|b| {
            let e = self.entities.all.get(&b.entity)?;
            let chunks = self.chunks.get(e.world())?;
            Some(FishingLine {
                position: e.position,
                velocity: e.velocity,
                depth: water::height(chunks, block_of(e.position)),
                on_ground: b.on_ground,
                lure: b.lure / LURE,
                luck: b.luck,
                biting: b.nibble > 0,
            })
        });
        self.worlds.set_client(player, |row| row.line = line);
    }

    /// Puts a plugin's bite on the player's line, or ends it. Does nothing without a line.
    pub(crate) fn bait_line(&mut self, player: EntityId, baited: Option<Baited>) {
        let Some(mut bobber) = self.projectiles.bobbers.remove(&player) else {
            return;
        };
        if let Some(baited) = baited {
            // It lasts until the plugin ends it.
            bobber.nibble = i32::MAX;
            bobber.baited = Some(baited);
            self.show_biting(&bobber, true);
            let pull = dip(&mut bobber);
            if let Some(e) = self.entities.all.get_mut(&bobber.entity) {
                e.velocity[1] = pull;
            }
        } else {
            self.end_bite(&mut bobber);
        }
        self.projectiles.bobbers.insert(player, bobber);
    }
}
