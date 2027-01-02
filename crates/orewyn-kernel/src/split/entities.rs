//! The tables that are keyed by entity.

use super::Split;
use crate::kernel::entities::Entities;
use crate::kernel::npcs::Npcs;
use crate::kernel::projectiles::Projectiles;
use crate::kernel::tick::State;
use crate::kernel::tracking::Tracking;

/// The entity tables of one part of the state. The lightning is with the weather.
#[derive(Default)]
pub(crate) struct EntityTables {
    pub(super) entities: Entities,
    pub(super) npcs: Npcs,
    pub(super) projectiles: Projectiles,
    pub(super) tracking: Tracking,
}

impl State {
    /// Takes them back.
    pub(crate) fn join_entities(&mut self, tables: EntityTables) {
        let EntityTables {
            entities,
            npcs,
            projectiles,
            tracking,
        } = tables;
        self.entities.join(entities);
        self.npcs.join(npcs);
        self.projectiles.join(projectiles);
        self.tracking.join(tracking);
    }
}
