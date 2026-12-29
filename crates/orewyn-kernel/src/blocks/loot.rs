//! What a broken block drops: its loot table, with the tool of who broke it.

use crate::kernel::item_flow::Cause;
use crate::model::item::ItemStack;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::game_rules::BLOCK_DROPS;
use orewyn_shared::world::loot::{BlockLoot, LootStack};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Drops the loot of every block that broke in this tick without a player: it lost what
    /// held it up, or a command destroyed it. Also lets the mobs that blocks spawn appear.
    pub(super) fn drop_broken(&mut self) {
        let mut broken = Vec::new();
        let mut emptied = Vec::new();
        let mut spawns = Vec::new();
        let mut releases = Vec::new();
        for (world, changed) in &mut self.blocks.changed {
            let mobs = std::mem::take(&mut changed.spawns);
            spawns.extend(mobs.into_iter().map(|m| (world.clone(), m)));
            let mobs = std::mem::take(&mut changed.releases);
            releases.extend(mobs.into_iter().map(|m| (world.clone(), m)));
            let blocks = std::mem::take(&mut changed.broken);
            broken.extend(blocks.into_iter().map(|b| (world.clone(), b)));
            let containers = std::mem::take(&mut changed.emptied);
            emptied.extend(containers.into_iter().map(|c| (world.clone(), c)));
        }
        for (world, (pos, container)) in emptied {
            self.spill_container(&world, pos, container, false);
        }
        for (world, (pos, state)) in broken {
            self.drop_block(&world, pos, state, None, None);
            let points = self.block_experience(&world, pos, state, None);
            self.drop_experience(&world, pos, points);
        }
        // What ran in a block entity that is gone does not go on in the one that took its place.
        for (world, chunks) in &mut self.chunks {
            for pos in chunks.forget_broken_entities() {
                self.inventories.furnaces.forget(world, pos);
                self.inventories.stands.forget(world, pos);
                self.inventories.campfires.remove(&(world.clone(), pos));
            }
        }
        for (world, (kind, at, yaw)) in spawns {
            self.spawn_from_egg(&world, kind, at, yaw);
        }
        for (world, released) in releases {
            self.release_from_bucket(&world, &released);
        }
    }

    /// Drops what the block of `state`, which was at `pos`, gives to `breaker`.
    pub(crate) fn drop_block(
        &mut self,
        world: &str,
        pos: Pos,
        state: u32,
        breaker: Option<EntityId>,
        explosion_radius: Option<f32>,
    ) {
        let stacks = self.block_loot(world, pos, state, breaker, explosion_radius);
        self.free_bees(world, pos, state, &stacks);
        for stack in stacks {
            self.making(Cause::Mined, |st| st.drop_from_block(world, pos, stack));
        }
    }

    /// Lets the bees of a broken hive out, unless one of its drops keeps them, as Silk
    /// Touch does.
    fn free_bees(&mut self, world: &str, pos: Pos, state: u32, drops: &[ItemStack]) {
        let chunks = self.chunks.get(world);
        let name = chunks.and_then(|c| c.registry()?.block_name(state));
        let Some(format) = self.inventories.data.format.as_ref() else {
            return;
        };
        let hive = name.and_then(crate::kernel::hives::entity_of).is_some();
        let kept = |s: &ItemStack| format.keeps_bees(&s.components);
        if hive && !drops.iter().any(kept) {
            self.empty_hive(world, pos);
        }
    }

    /// The stacks that a block of `state` at `pos` gives to `breaker`; none while the game rule turns
    /// block drops off.
    pub(super) fn block_loot(
        &mut self,
        world: &str,
        pos: Pos,
        state: u32,
        breaker: Option<EntityId>,
        explosion_radius: Option<f32>,
    ) -> Vec<ItemStack> {
        let rules = self.rules.of(&self.commands.rules, &self.cfg, world);
        if !rules.bool(BLOCK_DROPS) {
            return Vec::new();
        }
        let data = &self.inventories.data;
        let (Some(format), Some(book), Some(chunks)) = (
            data.format.as_ref(),
            self.worlds.loot_book(),
            self.chunks.get(world),
        ) else {
            return Vec::new();
        };
        let Some(registry) = chunks.registry() else {
            return Vec::new();
        };
        let (Some(block), Some(info)) = (registry.block_name(state), registry.state(state)) else {
            return Vec::new();
        };
        // A shulker box and a decorated pot drop themselves with what they keep
        // (`State::empty_container`).
        if block.ends_with("shulker_box") || block == "minecraft:decorated_pot" {
            return Vec::new();
        }
        let properties: Vec<(&str, &str)> = info.pairs().collect();
        let held = breaker
            .and_then(|p| self.inventories.players.get(&p))
            .and_then(|i| i.held())
            .map(|h| LootStack {
                item: h.kind.name.clone(),
                count: h.count.into(),
                components: format.components_json(h),
            });
        let kept = chunks
            .broken_entity(pos)
            .map(|nbt| format.entity_components(&data.table, nbt));
        let loot = BlockLoot {
            world,
            world_seed: chunks.seed(),
            block,
            properties: &properties,
            tool: held.as_ref(),
            by_player: breaker.is_some(),
            explosion_radius,
            block_entity: kept.as_ref().map(|(_, json)| json.as_str()),
        };
        let stacks = match book.block_drops(loot) {
            Ok(stacks) => stacks,
            Err(why) => {
                tracing::warn!(
                    minecraft.block.id = %block,
                    exception.message = %why,
                    "a block drops nothing"
                );
                return Vec::new();
            }
        };
        stacks
            .iter()
            .filter_map(|s| format.loot_stack(&data.table, &s.item, s.count, &s.components))
            .map(|mut stack| {
                if let Some((exact, _)) = &kept {
                    stack.components = format.keep_exact(&stack.components, exact).into();
                }
                stack
            })
            .collect()
    }
}
