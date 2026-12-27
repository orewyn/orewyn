//! What a bolt does to what stands by it, as vanilla does.

use crate::kernel::item_flow::Cause;
use orewyn_shared::world::physics::Aabb;

use super::Bolt;
use super::bolt::block_at;
use crate::kernel::boat;
use crate::kernel::entities::{Entity, target_size};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;
use crate::model::item::ItemStack;
use crate::model::{Deed, Difficulty, MetadataValue, SoundCategory};

/// How far a bolt reaches to each side, and how far above its foot.
const REACH: f64 = 3.0;
const HEIGHT: f64 = 6.0;
const DAMAGE: f32 = 5.0;
/// How far from a bolt that goes out an entity counts as standing by, and a player hears of it.
const SIGHT: f64 = 15.0;
const HEARD: f64 = 256.0;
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
        let mut victims = Vec::new();
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            if self
                .player_box(world, player)
                .is_some_and(|b| reach.intersects(&b))
            {
                bolt.hit.insert(player);
                victims.push("minecraft:player".to_owned());
                self.harm(player, "lightning_bolt", DAMAGE);
            }
        }
        let near: Vec<EntityId> = self
            .entities
            .all
            .iter()
            .filter(|(id, e)| e.world() == world && !bolt.hit.contains(id) && within(e, &reach))
            .map(|(&id, _)| id)
            .collect();
        for id in near {
            bolt.hit.insert(id);
            // Read before the blow, which may turn it into something else.
            victims.extend(self.entity_type(id));
            if let Some(new) = self.thunder_hit(world, id) {
                bolt.hit.insert(new);
            }
        }
        if let Some(by) = bolt.by
            && !victims.is_empty()
        {
            self.deed(by, || Deed::ChanneledLightning { victims });
        }
        self.strike_vehicles(world, &reach);
    }

    fn entity_type(&self, id: EntityId) -> Option<String> {
        let kind = self.entities.all.get(&id)?.kind.info()?.name;
        Some(format!("minecraft:{kind}"))
    }

    /// Tells the players near a bolt that goes out of it, with what stood by unharmed.
    pub(super) fn bolt_gone(&mut self, world: &str, at: [f64; 3], bolt: &Bolt) {
        let [x, y, z] = at;
        let near = Aabb {
            min: [x - SIGHT, y - SIGHT, z - SIGHT],
            max: [x + SIGHT, y + HEIGHT + SIGHT, z + SIGHT],
        };
        let bystanders: Vec<String> = self
            .entities
            .all
            .iter()
            .filter(|(id, e)| e.world() == world && !bolt.hit.contains(id) && within(e, &near))
            .filter_map(|(&id, _)| self.entity_type(id))
            .collect();
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            let sees = self.members.get(&player).is_some_and(|w| w == world)
                && self.activity.positions.get(&player).is_some_and(|p| {
                    let square: f64 = p
                        .block()
                        .iter()
                        .zip(at)
                        .map(|(a, b)| (a - b) * (a - b))
                        .sum();
                    square < HEARD * HEARD
                });
            if sees {
                let bystanders = bystanders.clone();
                self.deed(player, || Deed::LightningStrike {
                    bolt: at,
                    blocks_set_on_fire: bolt.fires,
                    bystanders,
                });
            }
        }
    }

    /// What one entity becomes. Returns the mob that took its place.
    fn thunder_hit(&mut self, world: &str, id: EntityId) -> Option<EntityId> {
        let entity = self.entities.all.get(&id)?;
        if entity.loose.is_some() {
            self.entity_destroyed(id);
            self.spill_bundle(id);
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
                    self.making(Cause::Loot, |st| {
                        st.drop_from_block(world, block_at(at), bowl);
                    });
                }
            }
            _ => {}
        }
        None
    }

    /// Puts a mob of `kind` where the mob of `id` stands, in its seat and under its riders.
    /// It stays for good.
    pub(crate) fn turn_into(&mut self, id: EntityId, kind: &str) -> Option<EntityId> {
        let old = self.entities.all.get(&id)?;
        let (world, at, rotation) = (old.world().clone(), old.position, old.rotation);
        let baby: Vec<_> = old
            .metadata
            .iter()
            .filter(|(i, _)| *i == BABY && kind == "zombified_piglin")
            .cloned()
            .collect();
        let name = old.name_taken();
        let new = self.add_lasting(&world, kind, at, rotation[0])?;
        let turned = self.entities.all.get_mut(&new)?;
        turned.describe(baby);
        turned.take_name(name);
        let tags = self.entities.tags.saved(id);
        self.entities.tags.load(new, &tags);
        self.hand_over_rides(id, new);
        self.remove_entity(id);
        Some(new)
    }

    fn strike_vehicles(&mut self, world: &str, reach: &Aabb) {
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
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let struck: Vec<u64> = chunks
            .boats
            .iter()
            .filter(|(_, b)| {
                reach.intersects(&Aabb::of_entity(b.position, boat::WIDTH, boat::HEIGHT))
            })
            .map(|(number, _)| number)
            .collect();
        for number in struck {
            self.damage_boat(world, number, Harm::hit(DAMAGE, None));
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
