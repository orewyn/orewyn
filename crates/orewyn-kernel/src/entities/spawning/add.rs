//! Puts a mob of the cycle into its world, and into its plugin's care when a rule of one
//! spawned it ([ADR-0418](../../../../../docs/adr/ADR-0418-plugin-mobs-join-the-spawn-cycle.md)).

use std::collections::BTreeMap;

use orewyn_shared::world::spawning::{Category, Group, Looks, NewMob, SpawnRule};
use orewyn_shared::world::ticks::TickRandom;

use super::{NATURAL_NUMBERS, SALT};

use crate::kernel::combat::Difficulty;
use crate::kernel::drops::block_of;
use crate::kernel::entities::{Entity, Natural, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::EntityKey;
use crate::model::Metadata;
use crate::model::appearance::Packed;
use orewyn_shared::world::mobs::Life;

impl State {
    /// The spawn rules of the plugins that run, each with its plugin.
    pub(super) fn spawn_rules(&self) -> Vec<(&str, &SpawnRule)> {
        let plugins: BTreeMap<&str, &[SpawnRule]> = self
            .slots
            .iter()
            .filter(|s| !s.manifest.spawns.is_empty())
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
        let id = self.staged.spawn(&mut self.store, world);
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
            self.staged.despawn(&mut self.store, world, id);
            return None;
        }
        let mut entity = Entity::new(world.to_owned(), uuid, kind, mob.position.into());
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
        // A plugin's mob looks as the plugin says, not as vanilla draws it.
        if entity.owner.is_none() {
            let looks = mob.looks.clone().unwrap_or_else(|| {
                self.looks_at(world, &mob.kind, mob.position.into(), random.next_u64())
            });
            entity.describe(shown(&mob.kind, &looks));
            if looks.baby {
                entity.grown_to(Life::newborn());
            }
        }
        entity.start_mannequin();
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        Some(id)
    }

    /// The looks of a mob of the type that is new at `position` and in no group.
    fn looks_at(&self, world: &str, kind: &str, position: [f64; 3], roll: u64) -> Looks {
        let Some(view) = self.chunks.get(world) else {
            return Looks::default();
        };
        let spawning = view.providers.spawning.as_ref();
        spawning.map_or_else(Looks::default, |s| {
            s.looks(
                view,
                kind,
                block_of(position).into(),
                roll,
                &mut Group::default(),
            )
        })
    }

    /// The variant or colour that a mob of the type gets at `position`, by its place.
    pub(crate) fn coat_at(
        &self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        roll: u64,
    ) -> Vec<Metadata> {
        shown(kind, &self.looks_at(world, kind, position, roll))
    }
}

/// What clients see of the looks of a mob of the type.
fn shown(kind: &str, looks: &Looks) -> Vec<Metadata> {
    let mut packed = Packed::default();
    for (key, value) in &looks.keys {
        packed.key(kind, key, value);
    }
    packed.finish()
}
