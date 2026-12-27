//! What the loot table of a mob that died gives to the player who killed it.

use orewyn_shared::world::loot::{EntityLoot, LootStack};

use crate::kernel::entities::Cube;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::appearance::DYES;
use crate::model::item::ItemStack;
use crate::model::{EquipmentSlot, MetadataValue};

/// The metadata index of a sheep's colour and shorn bit.
const WOOL: u8 = 18;

impl State {
    pub(super) fn mob_loot(
        &mut self,
        world: &str,
        id: EntityId,
        killer: Option<EntityId>,
    ) -> Vec<ItemStack> {
        let data = &self.inventories.data;
        let (Some(format), Some(book), Some(chunks), Some(e)) = (
            data.format.as_ref(),
            self.worlds.loot_book(),
            self.chunks.get(world),
            self.entities.all.get(&id),
        ) else {
            return Vec::new();
        };
        let Some(kind) = e.kind.info().map(|k| format!("minecraft:{}", k.name)) else {
            return Vec::new();
        };
        let wool = e.metadata.iter().find_map(|(index, value)| match value {
            MetadataValue::Byte(bits) if *index == WOOL => Some(*bits),
            _ => None,
        });
        let sheep = (kind == "minecraft:sheep").then(|| wool.unwrap_or(0));
        let held = killer
            .and_then(|p| self.inventories.players.get(&p))
            .and_then(|i| i.shown(EquipmentSlot::MainHand))
            .map(|h| LootStack {
                item: h.kind.name.clone(),
                count: h.count.into(),
                components: format.components_json(h),
            });
        let slayer = killer
            .and_then(|k| self.entities.all.get(&k))
            .and_then(|k| k.kind.info())
            .map(|k| format!("minecraft:{}", k.name));
        let loot = EntityLoot {
            world,
            world_seed: chunks.seed(),
            entity: &kind,
            color: sheep
                .and_then(|bits| DYES.get(usize::from(bits.cast_unsigned() & 0x0f)).copied()),
            sheared: sheep.is_some_and(|bits| bits & 0x10 != 0),
            size: Cube::of(e).map(|c| i32::from(c.size)),
            on_fire: e.wounds.exposure.burning(),
            killer: slayer.as_deref(),
            tool: held.as_ref(),
            table: e.body.as_ref().map(|b| b.loot.as_str()),
        };
        let stacks = book.entity_drops(loot).unwrap_or_else(|why| {
            tracing::warn!(
                minecraft.entity.type = %kind,
                exception.message = %why,
                "a mob drops nothing"
            );
            Vec::new()
        });
        stacks
            .iter()
            .filter_map(|s| format.loot_stack(&data.table, &s.item, s.count, &s.components))
            .collect()
    }
}
