//! Fills that plugins ask for with `host:loot/tables.fill`.

use uuid::Uuid;

use super::vehicle::Holding;
use crate::kernel::claims::{ContainerChoice, Start};
use crate::kernel::item_slots::Owner;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{Op, Sender, Worlds};
use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::packed;

/// The container of a fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FillTarget {
    /// The container block at a position, both halves of a large chest.
    Block(Pos),
    /// A cart or chest boat.
    Entity(Uuid),
}

/// A fill that waits for the end of the tick.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fill {
    pub world: String,
    pub into: FillTarget,
    /// What to fill with; `None` is the table and seed of the container itself.
    pub loot: Option<ContainerChoice>,
    /// Who opens it.
    pub opener: Option<Handle>,
}

impl Worlds {
    /// Asks to fill a container with loot at the end of the tick.
    ///
    /// # Errors
    ///
    /// A handle that is no world or no player, or too many changes in one tick.
    pub fn fill_loot(
        &self,
        by: &Sender<'_>,
        world: Handle,
        into: FillTarget,
        loot: Option<ContainerChoice>,
        opener: Option<Handle>,
    ) -> Result<(), String> {
        let (world, _) = self.row_of(world).ok_or("not a live world handle")?;
        if let Some(player) = opener {
            self.client(player)?;
        }
        let fill = Fill {
            world,
            into,
            loot,
            opener,
        };
        self.push_items(by, Op::FillLoot(Box::new(fill)))
    }
}

impl State {
    /// Fills the containers that a plugin's call met while they still had their loot table.
    pub(crate) fn fill_waiting(&mut self, world: &str, starts: &[Start]) {
        for start in starts {
            let pos = packed::block_at(start.at).into();
            if let Some((kind, _)) = self.container_at(world, pos) {
                self.unpack_loot(world, pos, kind, None);
            }
        }
    }

    /// Fills what a plugin asked for. A container that is gone by now is left alone.
    pub(crate) fn fill_asked(&mut self, fill: Fill) {
        let Fill {
            world,
            into,
            loot,
            opener,
        } = fill;
        let opener = opener.and_then(|handle| self.handles.resolve(handle));
        let loot = loot.map(|mut loot| {
            if let Some(player) = opener {
                loot.luck += self.luck_of(player);
            }
            loot
        });
        match into {
            FillTarget::Block(pos) => self.fill_asked_block(&world, pos, loot.as_ref(), opener),
            FillTarget::Entity(uuid) => {
                if let Some(Owner::Vehicle(at, held)) = self.slot_owner(uuid)
                    && at == world
                    && !matches!(held, Holding::Mount(_))
                {
                    self.fill_vehicle(&world, held, loot.as_ref(), opener);
                }
            }
        }
    }

    fn fill_asked_block(
        &mut self,
        world: &str,
        pos: Pos,
        loot: Option<&ContainerChoice>,
        opener: Option<EntityId>,
    ) {
        let Some((kind, halves)) = self.container_at(world, pos) else {
            return;
        };
        // A table that the plugin names goes into the named block alone.
        let into = if loot.is_some() { vec![pos] } else { halves };
        for half in into {
            self.fill_block(world, half, kind, loot, opener);
        }
    }
}
