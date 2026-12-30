//! What a bee senses of hives, flowers and the sky.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::mobs::{MobForage, MobHive, MobSurroundings};

use super::{ROOM, door, entity_of};
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;

/// How often a bee looks around.
const LOOK: u64 = 20;
/// The blocks in which it looks for a flower, and for a hive.
const FLOWERS: i32 = 5;
const HIVES: i32 = 20;
/// The ticks of a day in which bees stay in, from vanilla's `day` timeline.
const NIGHT: std::ops::Range<u64> = 12_542..23_460;

/// The metadata index of a bee's flags, and the flag of its nectar.
const NECTAR: (u8, i8) = (18, 0x08);

impl Entity {
    /// Whether it carries nectar.
    pub(super) fn has_nectar(&self) -> bool {
        let value = self.metadata.iter().find(|(i, _)| *i == NECTAR.0);
        matches!(value, Some((_, MetadataValue::Byte(bits))) if bits & NECTAR.1 != 0)
    }
}

impl State {
    /// What each mob that lives in a hive senses of it.
    pub(crate) fn foraging(&self, world: &str, ids: &[EntityId]) -> BTreeMap<EntityId, MobForage> {
        let Some(mobs) = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.mobs.clone())
        else {
            return BTreeMap::new();
        };
        ids.iter()
            .filter_map(|&id| {
                let kind = self.entities.all.get(&id)?.kind.info()?.name;
                Some((id, self.forage_of(id, &mobs.forages(kind)?)?))
            })
            .collect()
    }

    /// Shows whether the bee `id` carries nectar.
    pub(crate) fn set_nectar(&mut self, id: EntityId, nectar: bool) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        if e.has_nectar() != nectar {
            let value = MetadataValue::Byte(if nectar { NECTAR.1 } else { 0 });
            e.describe(vec![(NECTAR.0, value)]);
        }
    }

    /// Whether bees stay in their hive: it is night or it rains.
    ///
    /// `ponytail:` every dimension follows the clock of its world. Upgrade path: the
    /// `bees_stay_in_hive` attribute of the dimension.
    pub(super) fn stays_in_hive(&self, world: &str) -> bool {
        NIGHT.contains(&(self.worlds.day_time(world) % 24_000)) || self.raining(world)
    }

    /// What the mob `id` senses, if it forages from `flowers`.
    fn forage_of(&self, id: EntityId, flowers: &[String]) -> Option<MobForage> {
        let e = self.entities.all.get(&id)?;
        let looks = (self.tick + e.uuid.as_u64_pair().1 % LOOK).is_multiple_of(LOOK);
        let at = crate::kernel::drops::block_of(e.position);
        Some(MobForage {
            nectar: e.has_nectar(),
            homeward: self.stays_in_hive(e.world()),
            found: looks.then(|| MobSurroundings {
                flower: self.nearest_flower(e.world(), at, flowers).map(Into::into),
                hive: self.nearest_hive(e.world(), at),
            }),
        })
    }

    fn nearest_flower(&self, world: &str, at: Pos, flowers: &[String]) -> Option<Pos> {
        let chunks = self.chunks.get(world)?;
        let registry = chunks.registry()?;
        let side = -FLOWERS..=FLOWERS;
        let mut near = side.clone().flat_map(|x| {
            let side = side.clone();
            side.clone()
                .flat_map(move |y| side.clone().map(move |z| [x, y, z]))
        });
        let mut found: Option<(i32, Pos)> = None;
        near.by_ref().for_each(|[x, y, z]| {
            let far = x * x + y * y + z * z;
            let pos = [at[0] + x, at[1] + y, at[2] + z];
            let flower = found.is_none_or(|(best, _)| far < best)
                && chunks
                    .state(pos)
                    .and_then(|s| registry.block_name(s))
                    .is_some_and(|name| flowers.iter().any(|f| f == name));
            if flower {
                found = Some((far, pos));
            }
        });
        found.map(|(_, pos)| pos)
    }

    fn nearest_hive(&self, world: &str, at: Pos) -> Option<MobHive> {
        let chunks = self.chunks.get(world)?;
        let registry = chunks.registry()?;
        let format = self.inventories.data.format.as_ref()?;
        let [low, high] = [-HIVES, HIVES].map(|d| at.map(|v| v + d));
        chunks
            .block_entities_between(low, high)
            .filter(|(pos, _)| (low[1]..=high[1]).contains(&pos[1]))
            .filter_map(|(pos, nbt)| {
                let state = chunks.state(pos)?;
                entity_of(registry.block_name(state)?)?;
                let facing = registry.state(state)?.pairs().find(|p| p.0 == "facing")?.1;
                (format.occupants(nbt).len() < ROOM).then(|| MobHive {
                    hive: pos.into(),
                    door: door(pos, facing).into(),
                })
            })
            .min_by_key(|h| {
                let hive = <[i32; 3]>::from(h.hive);
                let far: i32 = (0..3).map(|i| (hive[i] - at[i]).pow(2)).sum();
                (far, hive)
            })
    }
}
