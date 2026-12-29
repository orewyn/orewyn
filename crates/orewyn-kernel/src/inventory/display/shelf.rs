//! Shelves: a click swaps the hand with a slot; a powered one swaps the hotbar with the three
//! slots of each shelf of its chain.

use orewyn_shared::world::behaviour::{Pos, Side};

use super::{Kind, set, stack_in};
use crate::kernel::blocks::horizontal_side_named;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hand};

/// The slots of a shelf, and the longest chain of shelves.
const SLOTS: u8 = 3;
const LONGEST: usize = 3;
/// The slots of the hotbar.
const HOTBAR: u8 = 9;

impl State {
    pub(super) fn use_shelf(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        slot: u8,
        hotbar: u8,
    ) -> bool {
        if self.property(world, pos, "powered") == Some("true") {
            self.swap_hotbar(player, world, pos);
            return true;
        }
        let held = self.inventory(player).hotbar(hotbar).cloned();
        let mut data = self.read_container(world, pos);
        let stored = stack_in(&data, slot);
        let key = match (&held, &stored) {
            (None, None) => return false,
            (None, Some(_)) => "block.shelf.take_item",
            (Some(_), Some(_)) => "block.shelf.single_swap",
            (Some(_), None) => "block.shelf.place_item",
        };
        set(&mut data, slot, held.clone());
        // A creative player keeps what they put on an empty slot.
        let creative = self.game_mode(player) == GameMode::Creative;
        let back = stored.or_else(|| held.filter(|_| creative));
        self.inventory(player).set_held(Hand::Main, hotbar, back);
        self.show_window(player);
        self.write_shelf(world, pos, &data);
        self.block_sound(world, pos, key, 1.0);
        true
    }

    fn write_shelf(&mut self, world: &str, pos: Pos, data: &crate::model::item::ContainerData) {
        self.write_container(world, pos, Kind::Shelf, data);
        self.show_block_entity(world, pos);
    }

    /// The shelves of the chain that the one at `pos` is in, from the left.
    fn shelf_chain(&self, world: &str, pos: Pos) -> Vec<Pos> {
        let Some(facing) = self
            .property(world, pos, "facing")
            .and_then(horizontal_side_named)
        else {
            return Vec::new();
        };
        let right = match facing {
            Side::North => Side::West,
            Side::West => Side::South,
            Side::South => Side::East,
            _ => Side::North,
        };
        let walk = |side: Side, part: &str| {
            let mut found = Vec::new();
            let mut at = pos;
            for _ in 1..LONGEST {
                at = side.from(at);
                match self.property(world, at, "side_chain") {
                    Some("center") => found.push(at),
                    Some(end) if end == part => {
                        found.push(at);
                        break;
                    }
                    _ => break,
                }
            }
            found
        };
        // Who looks at the front has the shelf's clockwise side on their right.
        let (mut chain, rest) = match self.property(world, pos, "side_chain") {
            Some("unconnected") | None => (Vec::new(), Vec::new()),
            Some(_) => (walk(right.opposite(), "left"), walk(right, "right")),
        };
        chain.reverse();
        chain.push(pos);
        chain.extend(rest);
        chain
    }

    fn swap_hotbar(&mut self, player: EntityId, world: &str, pos: Pos) {
        let chain = self.shelf_chain(world, pos);
        let first = HOTBAR - SLOTS * u8::try_from(chain.len()).unwrap_or(1).min(HOTBAR / SLOTS);
        let mut swapped = false;
        for (shelf, at) in (0..).zip(chain) {
            let mut data = self.read_container(world, at);
            let mut changed = false;
            for slot in 0..SLOTS {
                let hotbar = first + shelf * SLOTS + slot;
                let held = self.inventory(player).hotbar(hotbar).cloned();
                let stored = stack_in(&data, slot);
                if held.is_none() && stored.is_none() {
                    continue;
                }
                set(&mut data, slot, held);
                self.inventory(player).set_held(Hand::Main, hotbar, stored);
                changed = true;
            }
            if changed {
                self.write_shelf(world, at, &data);
                swapped = true;
            }
        }
        if swapped {
            self.show_window(player);
            self.block_sound(world, pos, "block.shelf.multi_swap", 1.0);
        }
    }
}
