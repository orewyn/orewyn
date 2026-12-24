//! What a bolt does to what stands by it, as vanilla's `thunderHit`.

use orewyn_shared::world::physics::Aabb;

use super::Bolt;
use super::bolt::block_at;
use crate::kernel::entities::{Entity, target_size};
use crate::kernel::minecart::Harm;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{Difficulty, MetadataValue, SoundCategory};

/// How far a bolt reaches to each side, and how far above its foot.
const REACH: f64 = 3.0;
const HEIGHT: f64 = 6.0;
const DAMAGE: f32 = 5.0;
/// The metadata indices of a baby, of a charged creeper and of the kind of a mooshroom.
const BABY: u8 = 16;
const POWERED: u8 = 17;
const MOOSHROOM_KIND: u8 = 18;

impl State {
    pub(super) fn bolt_hits(&mut self, world: &str, at: [f64; 3], bolt: &mut Bolt) {
        let [x, y, z] = at;
        let reach = Aabb {
            min: [x - REACH, y - REACH, z - REACH],
            max: [x + REACH, y + HEIGHT + REACH, z + REACH],
        };
        // Players are hurt on every tick of the flash; the pause after a blow spares them.
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            if self
                .player_box(world, player)
                .is_some_and(|b| reach.intersects(&b))
            {
                self.harm(player, "lightning_bolt", DAMAGE);
            }
        }
        let near: Vec<EntityId> = self
            .entities
            .all
            .iter()
            .filter(|(id, e)| e.world == world && !bolt.changed.contains(id) && within(e, &reach))
            .map(|(&id, _)| id)
            .collect();
        for id in near {
            bolt.changed.insert(id);
            if let Some(new) = self.thunder_hit(world, id) {
                bolt.changed.insert(new);
            }
        }
        self.strike_carts(world, &reach);
    }

    /// What one entity becomes. Returns the mob that took its place.
    fn thunder_hit(&mut self, world: &str, id: EntityId) -> Option<EntityId> {
        let entity = self.entities.all.get(&id)?;
        if entity.loose.is_some() {
            self.remove_entity(id);
            return None;
        }
        let (kind, at) = (entity.kind.info()?.name, entity.position);
        let peaceful = self.difficulty_of(world) == Difficulty::Peaceful;
        match kind {
            "pig" if !peaceful => return self.turn_into(id, "zombified_piglin"),
            "villager" if !peaceful => return self.turn_into(id, "witch"),
            "creeper" => {
                let entity = self.entities.all.get_mut(&id)?;
                entity.describe(vec![(POWERED, MetadataValue::Bool(true))]);
            }
            "mooshroom" => {
                let entity = self.entities.all.get_mut(&id)?;
                let brown = entity
                    .metadata
                    .contains(&(MOOSHROOM_KIND, MetadataValue::Int(1)));
                let other = i32::from(!brown);
                entity.describe(vec![(MOOSHROOM_KIND, MetadataValue::Int(other))]);
                let sound = "entity.mooshroom.convert";
                self.sound_near(world, at, sound, SoundCategory::Neutral, (2.0, 1.0));
            }
            // Its loot table drops a bowl when lightning kills it.
            "turtle" => {
                self.remove_entity(id);
                let bowl = self.inventories.data.table.get("minecraft:bowl");
                if let Some(bowl) = bowl.and_then(|k| ItemStack::new(k, 1)) {
                    self.drop_from_block(world, block_at(at), bowl);
                }
            }
            _ => {}
        }
        None
    }

    /// Puts a mob of `kind` where the mob of `id` stands. It stays for good.
    fn turn_into(&mut self, id: EntityId, kind: &str) -> Option<EntityId> {
        let old = self.entities.all.get(&id)?;
        let (world, at, rotation) = (old.world.clone(), old.position, old.rotation);
        let baby: Vec<_> = old
            .metadata
            .iter()
            .filter(|(i, _)| *i == BABY && kind == "zombified_piglin")
            .cloned()
            .collect();
        let new = self.add_lasting(&world, kind, at, rotation[0])?;
        self.entities.all.get_mut(&new)?.describe(baby);
        self.remove_entity(id);
        Some(new)
    }

    fn strike_carts(&mut self, world: &str, reach: &Aabb) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let struck: Vec<u64> = chunks
            .carts
            .iter()
            .filter(|(_, c)| reach.intersects(&Aabb::of_entity(c.position, 0.98, 0.7)))
            .map(|(number, _)| number)
            .collect();
        for number in struck {
            self.damage_cart(world, number, Harm::hit(DAMAGE, None));
        }
    }
}

/// Whether the body of an entity is within a bolt's reach.
fn within(entity: &Entity, reach: &Aabb) -> bool {
    let size = entity.kind.info().and_then(|k| target_size(k.name, entity));
    size.is_some_and(|(width, height)| {
        reach.intersects(&Aabb::of_entity(entity.position, width, height))
    })
}
