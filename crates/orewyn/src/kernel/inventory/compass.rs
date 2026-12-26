//! Compasses that point at a lodestone
//! ([ADR-0512](../../../../../docs/adr/ADR-0512-compasses-point-at-lodestones.md)).

use std::sync::Arc;

use orewyn_shared::world::behaviour::{ItemEdit, Pos};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::statistics::StatType;
use crate::model::{BlockDeed, NamedSound, SoundCategory};

const COMPASS: &str = "minecraft:compass";
const LODESTONE: &str = "minecraft:lodestone";
/// The slots of the player's window that vanilla ticks: armour, main, hotbar, off hand.
const TICKED: std::ops::RangeInclusive<usize> = 5..=45;

impl State {
    /// A use of a compass on a lodestone, which binds one compass to it. Returns whether
    /// it was one.
    pub(crate) fn bind_compass(
        &mut self,
        player: EntityId,
        block: Pos,
        hotbar: u8,
        held: &ItemStack,
        creative: bool,
    ) -> bool {
        if held.kind.name != COMPASS {
            return false;
        }
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let Some(format) = self.inventories.data.format.clone() else {
            return false;
        };
        if self.name_of_block(&world, block) != Some(LODESTONE) {
            return false;
        }
        let target = ItemEdit::Lodestone(Some((world.clone(), block)));
        let mut bound = held.clone();
        bound.count = 1;
        bound.components = Arc::from(format.edited(&held.components, &target));
        let inventory = self.inventory(player);
        if !creative && held.count == 1 {
            inventory.set_held(crate::model::Hand::Main, hotbar, Some(bound));
        } else {
            if !creative {
                inventory.use_one(hotbar);
            }
            self.store_or_drop(player, bound);
        }
        self.show_window(player);
        self.swing(player, crate::model::Hand::Main);
        let sound = NamedSound {
            name: "minecraft:item.lodestone_compass.lock".to_owned(),
            category: SoundCategory::Player,
            volume: 1.0,
            pitch: 1.0,
            seed: self.tick.cast_signed(),
        };
        self.play_named(&world, block.map(|v| f64::from(v) + 0.5), &sound);
        self.count(player, StatType::Used, COMPASS, 1);
        self.block_deed(player, BlockDeed::ItemUsedOn, block, Some(held));
        true
    }

    /// Takes the target from each carried compass whose lodestone is gone. Vanilla looks in
    /// the world of the player only, and so does this.
    pub(crate) fn tick_compasses(&mut self) {
        let Some(format) = self.inventories.data.format.clone() else {
            return;
        };
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            let Some(world) = self.members.get(&player).cloned() else {
                continue;
            };
            let carried = &self.inventory(player).own;
            let tracked: Vec<(usize, ItemStack, Pos)> = carried
                .iter()
                .enumerate()
                .filter(|(at, _)| TICKED.contains(at))
                .filter_map(|(at, stack)| Some((at, stack.as_ref()?)))
                .filter(|(_, s)| s.kind.name == COMPASS && !s.components.is_empty())
                .filter_map(|(at, s)| {
                    let (dimension, pos) = format.lodestone(&s.components)?;
                    (dimension == world).then(|| (at, s.clone(), pos))
                })
                .collect();
            let mut changed = false;
            for (at, stack, pos) in tracked {
                // A chunk that is not loaded keeps its target: nothing changes there.
                let block = self.name_of_block(&world, pos);
                if block.is_none_or(|name| name == LODESTONE) {
                    continue;
                }
                let components = format.edited(&stack.components, &ItemEdit::Lodestone(None));
                if let Some(Some(carried)) = self.inventory(player).own.get_mut(at) {
                    carried.components = components.into();
                    changed = true;
                }
            }
            if changed {
                self.show_window(player);
            }
        }
    }
}
