//! What a click on a block feeds or gives the player, and what drops from the block: a cake, a
//! full composter, a flower pot.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::combat::{Food, food};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;
use crate::model::item::ItemStack;

impl State {
    /// Whether a block that is food lets the player eat from it.
    pub(super) fn can_eat(&mut self, player: EntityId) -> bool {
        let creative = self.game_mode(player) == GameMode::Creative;
        let hunger = &self.fighter(player).hunger;
        food("cake").is_some_and(|f: &Food| f.edible(&hunger.food, creative))
    }

    /// What a click gives besides the changed blocks: drops and a bite.
    pub(super) fn hand_out(
        &mut self,
        player: EntityId,
        spills: Vec<(Pos, String)>,
        gives: Vec<String>,
        eats: Option<&str>,
    ) {
        self.spill(player, spills);
        self.give(player, gives);
        if let Some(food) = eats {
            self.eat_from_block(player, food);
        }
    }

    /// Puts one of each item into the player's inventory.
    fn give(&mut self, player: EntityId, gives: Vec<String>) {
        let named = !gives.is_empty();
        for name in gives {
            let kind = self.inventories.data.table.get(&name);
            if let Some(stack) = kind.and_then(|kind| ItemStack::new(kind, 1)) {
                self.made_flow(&stack, crate::kernel::item_flow::Cause::Crafted);
                self.store_or_drop(player, stack);
            }
        }
        if named {
            self.show_window(player);
        }
    }

    /// Feeds the player one bite of a food that stands as a block.
    fn eat_from_block(&mut self, player: EntityId, name: &str) {
        let Some(eaten) = food(name) else {
            return;
        };
        let feeds = self.cfg.parts.on(orewyn_contracts::Part::Hunger);
        let fighter = self.fighter(player);
        let mut food = fighter.hunger.food;
        // A bite of a block has no side effect, so there is nothing to roll.
        eaten.consume(&mut food, &mut fighter.living, 0.0);
        if feeds {
            fighter.hunger.food = food;
        }
        self.custom(player, "minecraft:eat_cake_slice", 1);
        self.send_vitals(player);
    }

    /// Drops one of each item above its position, in the player's world.
    fn spill(&mut self, player: EntityId, spills: Vec<(Pos, String)>) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        for ([x, y, z], name) in spills {
            let stack = self.inventories.data.table.get(&name);
            if let Some(stack) = stack.and_then(|kind| ItemStack::new(kind, 1)) {
                self.made_flow(&stack, crate::kernel::item_flow::Cause::Loot);
                self.drop_from_block(&world, [x, y + 1, z], stack);
            }
        }
    }
}
