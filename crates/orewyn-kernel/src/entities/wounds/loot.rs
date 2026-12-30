//! What the loot table of a mob that died gives.

use orewyn_shared::world::loot::{EntityLoot, LootStack, Slayer};

use crate::kernel::combat::Source;
use crate::kernel::entities::{Cube, fleece};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;
use crate::model::item::ItemStack;

impl State {
    pub(super) fn mob_loot(
        &mut self,
        world: &str,
        id: EntityId,
        killer: Option<EntityId>,
        last: Source,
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
        let (color, sheared) = fleece(e);
        let player = killer.filter(|k| self.members.contains_key(k));
        let held = player
            .and_then(|p| self.inventories.players.get(&p))
            .and_then(|i| i.shown(EquipmentSlot::MainHand))
            .map(|h| LootStack {
                item: h.kind.name.clone(),
                count: h.count.into(),
                components: format.components_json(h),
            });
        let mob = killer
            .and_then(|k| self.entities.all.get(&k))
            .and_then(|k| k.kind.info())
            .map(|k| format!("minecraft:{}", k.name));
        let slayer = player
            .map(|_| Slayer::Player(held.as_ref()))
            .or_else(|| mob.as_deref().map(Slayer::Mob));
        let combat = self.player_settings.combat.as_ref();
        let damage = combat
            .and_then(|d| d.damage_type(last.kind))
            .map(crate::kernel::combat::DamageType::id);
        let direct = last.direct.map(|d| format!("minecraft:{d}"));
        let loot = EntityLoot {
            world,
            world_seed: chunks.seed(),
            entity: &kind,
            color,
            variant: None,
            sheared,
            size: Cube::of(e).map(|c| i32::from(c.size)),
            on_fire: e.wounds.exposure.burning(),
            killer: slayer,
            direct: direct.as_deref(),
            damage: damage.as_deref(),
            by_player: e.wounds.hurt_by().is_some(),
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
