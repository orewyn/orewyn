//! Puts a mob of the cycle into its world, and into its plugin's care when a rule of one
//! spawned it ([ADR i0728](../../../../../../docs/adr/i0728-plugin-mobs-join-the-spawn-cycle.md)).

use std::collections::BTreeMap;

use orewyn_shared::world::spawning::{Category, NewMob, SpawnRule};
use orewyn_shared::world::ticks::TickRandom;

use super::{NATURAL_NUMBERS, SALT};
use crate::kernel::combat::Difficulty;
use crate::kernel::drops::block_of;
use crate::kernel::entities::{Entity, Natural, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::EntityKey;
use crate::model::{Metadata, MetadataValue};

/// The metadata index of a rabbit's coat.
const COAT: u8 = 18;

impl State {
    /// The spawn rules of the plugins that see a world, each with its plugin.
    pub(super) fn spawn_rules(&self, world: &str) -> Vec<(&str, &SpawnRule)> {
        // A plugin has one copy for each world or region; the copies share the manifest.
        let plugins: BTreeMap<&str, &[SpawnRule]> = self
            .slots
            .iter()
            .filter(|s| s.on && s.sees(world))
            .map(|s| (s.id().as_str(), s.manifest.spawns.as_slice()))
            .collect();
        plugins
            .into_iter()
            .flat_map(|(id, rules)| rules.iter().map(move |rule| (id, rule)))
            .collect()
    }

    /// Adds one mob of the cycle; `by` is the plugin whose rule spawned it, and the
    /// category of that rule.
    pub(crate) fn add_natural(
        &mut self,
        world: &str,
        seed: u64,
        mob: &NewMob,
        by: Option<(String, Category)>,
    ) -> Option<EntityId> {
        let kind = EntityKind::by_name(&mob.kind)?;
        // The entity ID is new in every world, so the UUID is too.
        let id = self.store.spawn();
        let mut random = TickRandom::new(&[seed, self.tick, SALT, id.0]);
        let uuid = uuid::Builder::from_random_bytes(
            (u128::from(random.next_u64()) << 64 | u128::from(random.next_u64())).to_be_bytes(),
        )
        .into_uuid();
        let (plugin, category) = by.unzip();
        // The plugin gets a number that is new for it, far above those it counts itself.
        let owner = plugin.map(|plugin| EntityKey {
            plugin,
            world: world.to_owned(),
            number: NATURAL_NUMBERS | u32::try_from(id.0 % u64::from(NATURAL_NUMBERS)).unwrap_or(0),
        });
        if let Some(key) = &owner
            && !self.worlds.adopt_entity(key, &mob.kind)
        {
            self.store.despawn(id);
            return None;
        }
        let mut entity = Entity::new(world.to_owned(), uuid, kind, mob.position);
        if let Some(key) = &owner {
            entity.owner = Some(key.clone());
            self.entities.owned.insert(key.clone(), id);
        }
        entity.rotation = [mob.yaw, 0.0];
        entity.new_goat(&mut random);
        entity.new_zombie(&mut random, self.difficulty_of(world) == Difficulty::Hard);
        entity.natural = Some(Natural {
            width: mob.width,
            height: mob.height,
            category,
            age: 0,
            idle: 0,
        });
        if let Some(coat) = self.coat_at(world, &mob.kind, mob.position, random.next_u64()) {
            entity.describe(vec![coat]);
        }
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        Some(id)
    }

    /// The coat that a mob of the type gets at `position`, for the types whose coat is by
    /// the biome.
    pub(crate) fn coat_at(
        &self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        roll: u64,
    ) -> Option<Metadata> {
        let view = self.chunks.get(world)?;
        let spawning = view.providers.spawning.as_ref()?;
        let roll = u32::try_from(roll >> 32).unwrap_or_default();
        let coat = spawning.coat(view, kind, block_of(position), roll)?;
        Some((COAT, MetadataValue::Int(coat)))
    }
}
