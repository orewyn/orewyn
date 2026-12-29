//! The decorated pot: one stack that goes in by hand and comes out only when the pot breaks.

use orewyn_shared::world::behaviour::{BlockView, Effect, Pos};
use orewyn_shared::world::game_rules::PROJECTILES_CAN_BREAK_BLOCKS;

use super::{Kind, set, stack_in};
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::write::Editor;
use crate::kernel::inventory::Emptied;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{GameMode, UseOnBlock};

/// How a pot wobbles: the parameter of its block event.
const TAKES: u8 = 0;
const REFUSES: u8 = 1;

impl State {
    pub(super) fn use_pot(
        &mut self,
        player: EntityId,
        world: &str,
        used: &UseOnBlock,
        hotbar: u8,
    ) -> bool {
        let pos = used.block;
        let held = self.inventory(player).in_hand(used.hand, hotbar).cloned();
        let mut data = self.read_container(world, pos);
        let stored = stack_in(&data, 0);
        let fits = held.filter(|held| {
            stored
                .as_ref()
                .is_none_or(|s| s.same_as(held) && s.count < s.kind.max_stack)
        });
        let Some(held) = fits else {
            self.block_sound(world, pos, "block.decorated_pot.insert_fail", 1.0);
            self.wobble_pot(world, pos, REFUSES);
            return true;
        };
        let count = stored.map_or(0, |s| s.count) + 1;
        set(&mut data, 0, held.with_count(count));
        if self.game_mode(player) != GameMode::Creative {
            self.inventory(player).use_one_of(used.hand, hotbar);
            self.show_window(player);
        }
        self.used(player, &held.kind.name);
        self.write_container(world, pos, Kind::Pot, &data);
        let full = f32::from(count) / f32::from(held.kind.max_stack.max(1));
        let pitch = 0.7 + 0.5 * full;
        self.block_sound(world, pos, "block.decorated_pot.insert", pitch);
        self.wobble_pot(world, pos, TAKES);
        true
    }

    /// The block event that wobbles the pot on every client that sees it.
    fn wobble_pot(&mut self, world: &str, pos: Pos, style: u8) {
        let block = self.chunks.get(world).and_then(|chunks| {
            let state = chunks.state(pos)?;
            chunks.registry()?.vanilla_block(state)
        });
        if let Some(block) = block {
            let effect = Effect::Block {
                action: 1,
                param: style,
                block,
            };
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            changed.cues.push(Cue::new(pos, effect));
        }
    }

    /// What a broken pot drops: what it held, and itself with its sherds. A cracked one falls
    /// into its four sherds and bricks instead.
    pub(crate) fn empty_pot(&mut self, world: &str, pos: Pos, emptied: Emptied, creative: bool) {
        let registry = self.chunks.get(world).and_then(|c| c.registry());
        let state = registry.and_then(|r| r.state(emptied.state));
        let cracked = state.is_some_and(|s| s.pairs().any(|p| p == ("cracked", "true")));
        let mut drops: Vec<ItemStack> = emptied.data.items.into_iter().map(|i| i.1).collect();
        // The pot or its sherds, which were the block.
        let mut made = Vec::new();
        let data = &self.inventories.data;
        let nbt = emptied.nbt.as_deref();
        let one = |name: &str| ItemStack::new(data.table.get(name)?, 1);
        if let (Some(format), Some(nbt)) = (&data.format, nbt) {
            if cracked {
                let sherds: Vec<_> = format.sherds(nbt).iter().filter_map(|n| one(n)).collect();
                made.extend(sherds.iter().cloned());
                drops.extend(sherds);
            } else if !creative {
                let pot = one("minecraft:decorated_pot").map(|mut pot| {
                    pot.components = format.picked(&data.table, nbt, &[], false).into();
                    pot
                });
                made.extend(pot.iter().cloned());
                drops.extend(pot);
            }
        }
        for stack in &made {
            self.made_flow(stack, crate::kernel::item_flow::Cause::Mined);
        }
        for stack in drops {
            self.drop_from_block(world, pos, stack);
        }
    }
}

impl State {
    /// Cracks the pot at `pos` when a tool breaks it, unless the tool has Silk Touch
    /// (`#breaks_decorated_pots`, `#prevents_decorated_pot_shattering`).
    pub(crate) fn crack_pot(&mut self, player: EntityId, world: &str, pos: Pos) {
        let inventory = self.inventories.players.get(&player);
        let Some(tool) = inventory.and_then(|i| i.held()) else {
            return;
        };
        let name = &*tool.kind.name;
        let blunt = ["_sword", "_axe", "_pickaxe", "_shovel", "_hoe"];
        let breaks = blunt.iter().any(|end| name.ends_with(end))
            || matches!(name, "minecraft:trident" | "minecraft:mace");
        let format = self.inventories.data.format.as_ref();
        let silk = format.is_some_and(|f| {
            let enchantments = f.enchantments(&tool.components);
            enchantments.iter().any(|e| e.0 == "minecraft:silk_touch")
        });
        if breaks && !silk {
            self.crack(world, pos);
        }
    }

    /// A projectile shatters the pot that it hits, unless the game rule spares blocks.
    pub(crate) fn shatter_pot(&mut self, world: &str, pos: Pos) {
        let rules = self.rules.of(&self.commands.rules, &self.cfg, world);
        let spared = !rules.bool(PROJECTILES_CAN_BREAK_BLOCKS);
        if spared || !matches!(self.container_at(world, pos), Some((Kind::Pot, _))) {
            return;
        }
        self.crack(world, pos);
        self.empty_container(world, pos, false);
        if let Some(chunks) = self.chunks.get_mut(world) {
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            Editor::new(chunks, changed).remove_broken(pos);
        }
    }

    fn crack(&mut self, world: &str, pos: Pos) {
        self.set_property(world, pos, "cracked", "true");
    }
}
