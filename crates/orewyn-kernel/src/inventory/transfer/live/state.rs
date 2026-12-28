//! What the instance asks of the items: waking them, using them on blocks and dispensing.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Dispensed, Pos, Side};

use super::super::{Store, craft, dispense};
use super::Running;
use crate::kernel::inventory::container::Kind;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

impl State {
    /// A dispenser's carved pumpkin or wither skeleton skull: it goes only into air.
    pub(super) fn dispense_head(
        &mut self,
        world: &str,
        pos: Pos,
        facing: Side,
        stack: &ItemStack,
    ) -> bool {
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        if chunks.state(pos) != Some(chunks.air()) {
            return false;
        }
        // As vanilla's `RotationSegment`: sixteenths from south, and none up or down.
        let rotation = match facing {
            Side::West => "4",
            Side::North => "8",
            Side::East => "12",
            Side::South | Side::Down | Side::Up => "0",
        };
        let name = stack.kind.name.as_str();
        let turned: &[(&str, &str)] = if name == "minecraft:wither_skeleton_skull" {
            &[("rotation", rotation)]
        } else {
            &[]
        };
        let head = chunks
            .registry()
            .and_then(|r| r.state_id_or_default(name, turned));
        head.is_some_and(|head| self.build_with_head(world, pos, head, None))
    }

    /// Takes up a hopper, or a crafter that was saved while it showed a craft.
    pub(crate) fn wake_transfer(&mut self, world: &str, pos: Pos) {
        let kind = self.container_at(world, pos).map(|c| c.0);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        match kind {
            Some(Kind::Hopper) => chunks.live.hoppers.add(pos),
            Some(Kind::Crafter) if craft::crafting(chunks, pos) => {
                chunks.live.crafting.insert(pos, 1);
            }
            Some(Kind::Jukebox) => self.wake_jukebox(world, pos),
            _ => {}
        }
    }

    /// Does to the blocks what a dispenser would with `used`, where they take it.
    pub(crate) fn use_on_blocks(&mut self, world: &str, used: &Dispensed<'_>) {
        let items = Arc::clone(&self.inventories.data);
        let mut store = Running {
            state: self,
            world,
            items,
        };
        store.use_item(used);
    }

    /// Gives out the items of the dispensers, droppers and crafters whose tick ran.
    pub(crate) fn tick_dispensers(&mut self) {
        let waiting: Vec<(String, Vec<Pos>)> = self
            .chunks
            .iter_mut()
            .map(|(name, c)| (name.clone(), std::mem::take(&mut c.live.dispensing)))
            .filter(|(_, dispensing)| !dispensing.is_empty())
            .collect();
        for (world, dispensing) in waiting {
            for pos in dispensing {
                let items = Arc::clone(&self.inventories.data);
                let mut store = Running {
                    state: self,
                    world: &world,
                    items,
                };
                dispense::dispense(&mut store, pos);
            }
        }
        let crafting: Vec<String> = self
            .chunks
            .iter()
            .filter(|(_, c)| !c.live.crafting.is_empty())
            .map(|(name, _)| name.clone())
            .collect();
        for world in crafting {
            let items = Arc::clone(&self.inventories.data);
            craft::cool_down(&mut Running {
                state: self,
                world: &world,
                items,
            });
        }
    }
}
