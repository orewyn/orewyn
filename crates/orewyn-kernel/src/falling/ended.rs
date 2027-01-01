//! What the falling blocks that ended do to the world around them: the heavy ones hurt who is
//! there, and those that could not land drop their items.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;

use super::Struck;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::item_flow::Cause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;
use crate::model::item::ItemStack;

impl State {
    /// Follows up the blocks that ended in this tick.
    pub(crate) fn end_falls(&mut self) {
        let (mut struck, mut dropped, mut placed) = (Vec::new(), Vec::new(), Vec::new());
        for (world, chunks) in &mut self.chunks {
            let hits = std::mem::take(&mut chunks.falls.struck);
            struck.extend(hits.into_iter().map(|s| (world.clone(), s)));
            let items = std::mem::take(&mut chunks.falls.dropped);
            dropped.extend(items.into_iter().map(|d| (world.clone(), d)));
            let blocks = std::mem::take(&mut chunks.falls.placed);
            placed.extend(blocks.into_iter().map(|b| (world.clone(), b)));
        }
        for (world, (pos, state, nbt)) in placed {
            self.fill_fallen(&world, pos, state, &nbt);
        }
        for (world, struck) in struck {
            self.hit_players(&world, &struck);
            self.hit_mobs(&world, &struck);
        }
        for (world, (at, state)) in dropped {
            self.drop_fallen(&world, at, state);
        }
    }

    fn hit_players(&mut self, world: &str, struck: &Struck) {
        let under = |&player: &EntityId| {
            let p = self.activity.positions.get(&player);
            let body =
                p.map(|p| Aabb::of_entity([p.x, p.y, p.z].into(), 0.6, self.player_height(player)));
            self.members
                .get(&player)
                .is_some_and(|w| w.as_str() == world)
                && body.is_some_and(|body| body.intersects(&struck.at))
        };
        let hit: Vec<EntityId> = self.players.values().copied().filter(under).collect();
        for player in hit {
            let mode = self.worlds.with_row(player, |c| c.mode);
            if mode != Some(GameMode::Spectator) {
                self.harm(player, struck.kind, struck.damage);
            }
        }
    }

    fn hit_mobs(&mut self, world: &str, struck: &Struck) {
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let mut hit = self.entities.all.near(world, &struck.at);
        hit.retain(|&id| {
            let e = self.entities.all.get(&id);
            e.is_some_and(|e| {
                mob_size(e).is_some_and(|(width, height)| {
                    Aabb::of_entity(e.position.into(), width, height).intersects(&struck.at)
                })
            })
        });
        for id in hit {
            self.hurt_mob(&data, id, struck.kind, struck.damage);
        }
    }

    /// Gives the block that landed at `pos` the block entity data that fell with it, as
    /// vanilla's `TileEntityData`.
    fn fill_fallen(&mut self, world: &str, pos: Pos, state: u32, nbt: &[u8]) {
        let Some(format) = self.container_format(world) else {
            return;
        };
        let Some(registry) = self.chunks.get(world).and_then(WorldChunks::registry) else {
            return;
        };
        let kind = registry
            .block_name(state)
            .and_then(|name| registry.block_entity_of(name));
        let Some((kind, data)) = kind.zip(format.fallen_data(nbt)) else {
            return;
        };
        let entity = format.with_data(kind, &data);
        self.write_block_entities(world, vec![(pos, entity)]);
    }

    /// The item of the block of `state`, at `at`.
    ///
    /// `ponytail:` the item of the same name, which every block that vanilla lets fall has.
    /// Upgrade path: the table of the items that place blocks, for a plugin that makes another
    /// block fall.
    fn drop_fallen(&mut self, world: &str, at: [f64; 3], state: u32) {
        let chunks = self.chunks.get(world);
        let name = chunks.and_then(|c| c.registry()?.block_name(state));
        let kind = name.and_then(|name| self.inventories.data.table.get(name));
        if let Some(stack) = kind.and_then(|k| ItemStack::new(k, 1)) {
            self.made_flow(&stack, Cause::Loot);
            self.drop_from_entity(world, at, stack);
        }
    }
}
