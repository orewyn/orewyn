//! What a click on a block feeds the player, and what drops from the block: a cake, a full
//! composter.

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
        eats: Option<&str>,
    ) {
        self.spill(player, spills);
        if let Some(food) = eats {
            self.eat_from_block(player, food);
        }
    }

    /// Feeds the player one bite of a food that stands as a block.
    fn eat_from_block(&mut self, player: EntityId, name: &str) {
        let Some(eaten) = food(name) else {
            return;
        };
        let fighter = self.fighter(player);
        // A bite of a block has no side effect, so there is nothing to roll.
        eaten.consume(&mut fighter.hunger.food, &mut fighter.living, 0.0);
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
                self.drop_from_block(&world, [x, y + 1, z], stack);
            }
        }
    }
}
