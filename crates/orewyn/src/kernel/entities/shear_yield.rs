//! What shears would take from a mob.

use orewyn_shared::world::ticks::TickRandom;

use super::shearing::{BOGGED_SHORN, PUMPKIN, SHORN, byte};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;
use crate::model::item::ItemStack;

const SALT: u64 = 0x0073_6865_6172;
/// The metadata index of the kind of a mooshroom.
const MOOSHROOM_KIND: u8 = 18;

impl State {
    /// What shears would take from the mob; `None` if it is not ready for them.
    pub(super) fn shear_yield(&self, id: EntityId) -> Option<Vec<ItemStack>> {
        let e = self.entities.all.get(&id)?;
        let kind = e.kind.info()?.name;
        let baby = e.life.is_baby();
        let mut random = TickRandom::new(&[SALT, self.tick, id.0]);
        let (item, count) = match kind {
            "sheep" => {
                let wool = byte(e, SHORN.0, 0);
                if baby || wool & SHORN.1 != 0 {
                    return None;
                }
                let colour = usize::from(wool.cast_unsigned() & 0x0f);
                let dye = crate::model::appearance::DYES.get(colour)?;
                (format!("minecraft:{dye}_wool"), 1 + random.next_below(3))
            }
            "snow_golem" => {
                if byte(e, PUMPKIN.0, PUMPKIN.1) & PUMPKIN.1 == 0 {
                    return None;
                }
                ("minecraft:carved_pumpkin".to_owned(), 1)
            }
            "bogged" => {
                if e.metadata
                    .contains(&(BOGGED_SHORN, MetadataValue::Bool(true)))
                {
                    return None;
                }
                let two = [0; 2].map(|_| mushroom(random.next_below(2) == 0));
                return Some(two.iter().filter_map(|m| self.one_of(m)).collect());
            }
            "mooshroom" if !baby => {
                let brown = e
                    .metadata
                    .contains(&(MOOSHROOM_KIND, MetadataValue::Int(1)));
                (mushroom(brown).to_owned(), 5)
            }
            _ => return None,
        };
        Some((0..count).filter_map(|_| self.one_of(&item)).collect())
    }

    fn one_of(&self, item: &str) -> Option<ItemStack> {
        let kind = self.inventories.data.table.get(item)?;
        ItemStack::new(kind, 1)
    }
}

const fn mushroom(brown: bool) -> &'static str {
    if brown {
        "minecraft:brown_mushroom"
    } else {
        "minecraft:red_mushroom"
    }
}
