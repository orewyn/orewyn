//! Decorated pots, chiseled bookshelves and shelves: blocks that take and give items by hand and
//! show them, as vanilla's `DecoratedPotBlock`, `ChiseledBookShelfBlock` and `ShelfBlock` do.
//!
//! `ponytail:` a pot neither wobbles nor throws dust. Upgrade path: the block event and the
//! particles of vanilla's `DecoratedPotBlockEntity`.

use orewyn_shared::world::behaviour::{BlockView, Effect, Flags, Pos, Side};

use super::container::Kind;
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ContainerData, ItemStack};
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand, UseOnBlock};

mod pot;
mod shelf;

/// Whether the item goes into a chiseled bookshelf (`#bookshelf_books`).
pub(crate) fn is_book(stack: &ItemStack) -> bool {
    matches!(
        stack.kind.name.strip_prefix("minecraft:"),
        Some("book" | "writable_book" | "written_book" | "enchanted_book" | "knowledge_book")
    )
}

/// The column of the front face that a click at `at` hit, from the left, of three.
fn column(facing: Side, at: [f32; 3]) -> u8 {
    let [x, _, z] = at;
    let across = match facing {
        Side::North => 1.0 - x,
        Side::South => x,
        Side::West => z,
        _ => 1.0 - z,
    };
    if across * 3.0 >= 2.0 {
        2
    } else {
        u8::from(across * 3.0 >= 1.0)
    }
}

fn stack_in(data: &ContainerData, slot: u8) -> Option<ItemStack> {
    let found = data.items.iter().find(|i| i.0 == slot);
    found.map(|i| i.1.clone())
}

/// Puts `stack` into `slot`, or empties it.
fn set(data: &mut ContainerData, slot: u8, stack: Option<ItemStack>) {
    data.items.retain(|i| i.0 != slot);
    data.items.extend(stack.map(|s| (slot, s)));
    data.items.sort_by_key(|i| i.0);
}

impl Editor<'_> {
    /// Gives the bookshelf at `pos` the state that shows which of its slots hold a book.
    pub(crate) fn show_books(&mut self, pos: Pos, data: &ContainerData) {
        let Some(state) = self.chunks.state(pos) else {
            return;
        };
        let Some(registry) = self.chunks.registry() else {
            return;
        };
        let (Some(name), Some(info)) = (registry.block_name(state), registry.state(state)) else {
            return;
        };
        let properties: Vec<(&str, &str)> = info
            .pairs()
            .map(|(key, value)| {
                let slot = key.strip_prefix("slot_").and_then(|k| k.chars().next());
                let slot = slot.and_then(|c| c.to_digit(10));
                let filled = slot.map(|n| data.items.iter().any(|i| u32::from(i.0) == n));
                let value = filled.map_or(value, |f| if f { "true" } else { "false" });
                (key, value)
            })
            .collect();
        if let Some(next) = registry.state_id(name, &properties).filter(|&n| n != state) {
            self.change(pos, next, Flags::SHAPES);
        }
    }
}

impl State {
    /// A use of a block that shows its items. Returns whether it answered.
    pub(crate) fn use_display(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        face: Side,
        hotbar: u8,
    ) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let pos = used.block;
        match self.container_at(&world, pos) {
            Some((Kind::Pot, _)) => self.use_pot(player, &world, used, hotbar),
            Some((kind @ (Kind::Bookshelf | Kind::Shelf), _)) => {
                if self.property(&world, pos, "facing").and_then(side_named) != Some(face) {
                    return false;
                }
                let column = column(face, used.cursor);
                if kind == Kind::Shelf {
                    return used.hand == Hand::Main
                        && self.use_shelf(player, &world, pos, column, hotbar);
                }
                let slot = column + if used.cursor[1] > 0.5 { 0 } else { 3 };
                self.use_bookshelf(player, &world, pos, slot, (used.hand, hotbar));
                true
            }
            _ => false,
        }
    }

    fn use_bookshelf(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        slot: u8,
        (hand, hotbar): (Hand, u8),
    ) {
        let held = self.inventory(player).in_hand(hand, hotbar).cloned();
        let mut data = self.read_container(world, pos);
        let stored = stack_in(&data, slot);
        let creative = self.game_mode(player) == GameMode::Creative;
        let book = held.filter(is_book);
        let (moved, key) = if let (Some(book), None) = (&book, &stored) {
            set(&mut data, slot, book.with_count(1));
            if !creative {
                self.inventory(player).use_one_of(hand, hotbar);
            }
            self.count(player, StatType::Used, &book.kind.name, 1);
            (book.clone(), "insert")
        } else if let Some(stored) = stored {
            set(&mut data, slot, None);
            self.store_or_drop(player, stored.clone());
            (stored, "pickup")
        } else {
            return;
        };
        self.show_window(player);
        self.write_container(world, pos, Kind::Bookshelf, &data);
        let enchanted = if &*moved.kind.name == "minecraft:enchanted_book" {
            ".enchanted"
        } else {
            ""
        };
        let sound = format!("block.chiseled_bookshelf.{key}{enchanted}");
        self.block_sound(world, pos, &sound, 1.0);
    }

    /// The value of a property of the block at `pos`.
    pub(crate) fn property(&self, world: &str, pos: Pos, name: &str) -> Option<&str> {
        let chunks = self.chunks.get(world)?;
        let state = chunks.registry()?.state(chunks.state(pos)?)?;
        let found = state.pairs().find(|p| p.0 == name);
        found.map(|p| p.1)
    }

    /// Plays a sound of the block at `pos` to everyone near.
    pub(super) fn block_sound(&mut self, world: &str, pos: Pos, key: &str, pitch: f32) {
        let chunks = self.chunks.get(world);
        let sound = chunks.and_then(|c| {
            let provider = c.behaviour(c.state(pos)?)?;
            provider.named_sound(key, 1.0, pitch)
        });
        if let Some(sound) = sound {
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            changed.cues.push(Cue::new(pos, Effect::Sound(sound)));
        }
    }
}

fn side_named(name: &str) -> Option<Side> {
    Some(match name {
        "north" => Side::North,
        "south" => Side::South,
        "west" => Side::West,
        "east" => Side::East,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_of_a_front_run_from_the_left_of_who_looks_at_it() {
        assert_eq!(column(Side::South, [0.1, 0.5, 1.0]), 0);
        assert_eq!(column(Side::South, [0.9, 0.5, 1.0]), 2);
        assert_eq!(column(Side::North, [0.9, 0.5, 0.0]), 0);
        assert_eq!(column(Side::West, [0.0, 0.5, 0.5]), 1);
        assert_eq!(column(Side::East, [1.0, 0.5, 0.9]), 0);
    }
}
