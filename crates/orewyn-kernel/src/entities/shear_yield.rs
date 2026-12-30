//! What a living mob gives: the roll of the loot table of one of its rules.

use orewyn_shared::world::loot::EntityLoot;

use super::Entity;
use super::gear::equipment;
use super::shearing::{BOGGED_SHORN, PUMPKIN, SHORN, byte};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;
use crate::model::appearance::DYES;
use crate::model::item::ItemStack;

/// The metadata index of the kind of a mooshroom.
const MOOSHROOM_KIND: u8 = 18;

/// The colour of a sheep, and whether it is shorn.
pub(super) fn fleece(e: &Entity) -> (Option<&'static str>, bool) {
    if e.kind.info().is_none_or(|k| k.name != "sheep") {
        return (None, false);
    }
    let bits = byte(e, SHORN.0, 0);
    let colour = DYES.get(usize::from(bits.cast_unsigned() & 0x0f));
    (colour.copied(), bits & SHORN.1 != 0)
}

/// The variant that loot tables ask a type for: a mooshroom's by its name, that of a
/// registry by its ID.
fn variant_of(e: &Entity) -> Option<String> {
    let kind = e.kind.info()?.name;
    if kind == "mooshroom" {
        let brown = (MOOSHROOM_KIND, MetadataValue::Int(1));
        let name = if e.metadata.contains(&brown) {
            "brown"
        } else {
            "red"
        };
        return Some(name.to_owned());
    }
    let named = e.metadata.iter().find_map(|(_, value)| match value {
        MetadataValue::Variant(_, name) => Some(&**name),
        _ => None,
    });
    // A chicken without one is temperate.
    let name = named.or_else(|| (kind == "chicken").then_some("temperate"))?;
    Some(format!("minecraft:{name}"))
}

/// Whether it shows that shears have taken what it had.
fn is_shorn(e: &Entity) -> bool {
    match e.kind.info().map(|k| k.name) {
        Some("sheep") => fleece(e).1,
        Some("snow_golem") => byte(e, PUMPKIN.0, PUMPKIN.1) & PUMPKIN.1 == 0,
        Some("bogged") => {
            let shorn = (BOGGED_SHORN, MetadataValue::Bool(true));
            e.metadata.contains(&shorn)
        }
        _ => false,
    }
}

impl State {
    /// What shears would take from the mob; `None` if it is not ready for them.
    pub(super) fn shear_yield(&self, id: EntityId) -> Option<Vec<ItemStack>> {
        let e = self.entities.all.get(&id)?;
        if e.life.is_baby() || is_shorn(e) {
            return None;
        }
        let kind = e.kind.info()?.name;
        let rules = self.mob_rules(e.world(), kind).shearing?;
        if let Some(worn) = rules.worn {
            let held = e.gear.as_deref()?.get(equipment(worn.slot))?;
            let taken = worn.item.is_none_or(|item| held.kind.name == item);
            return taken.then(|| vec![held.clone()]);
        }
        Some(self.roll_for(id, &rules.table))
    }

    /// What the loot table `table` gives for the living mob `id`, one item in each stack, as
    /// a mob drops them.
    pub(super) fn roll_for(&self, id: EntityId, table: &str) -> Vec<ItemStack> {
        let data = &self.inventories.data;
        let (Some(format), Some(book), Some(e)) = (
            data.format.as_ref(),
            self.worlds.loot_book(),
            self.entities.all.get(&id),
        ) else {
            return Vec::new();
        };
        let (Some(kind), Some(chunks)) = (e.kind.info(), self.chunks.get(e.world())) else {
            return Vec::new();
        };
        let kind = format!("minecraft:{}", kind.name);
        let (color, sheared) = fleece(e);
        let variant = variant_of(e);
        let loot = EntityLoot {
            world: e.world(),
            world_seed: chunks.seed(),
            entity: &kind,
            color,
            variant: variant.as_deref(),
            sheared,
            size: None,
            on_fire: e.wounds.exposure.burning(),
            killer: None,
            direct: None,
            damage: None,
            by_player: false,
            table: Some(table),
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
            .flat_map(|s| {
                let one = format.loot_stack(&data.table, &s.item, 1, &s.components);
                std::iter::repeat_n(one, usize::try_from(s.count).unwrap_or(0))
            })
            .flatten()
            .collect()
    }
}
