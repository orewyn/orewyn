//! The area effect cloud of a lingering potion, as vanilla's `AreaEffectCloud`.
//!
//! `ponytail:` clouds are not saved; upgrade path: the entity files of issue 191.

use std::collections::BTreeMap;

use orewyn_shared::world::physics::Aabb;
use uuid::Uuid;

use crate::kernel::combat::Potion;
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{EffectInstance, MetadataValue};

/// The metadata indices of the radius, of whether it still waits, and of its particle.
const RADIUS: u8 = 8;
const WAITING: u8 = 9;
const PARTICLE: u8 = 10;
/// The numbers of a cloud of a lingering potion.
const START_RADIUS: f32 = 3.0;
const DURATION: u32 = 600;
const WAIT: u32 = 10;
const RADIUS_PER_TICK: f32 = -START_RADIUS / 600.0;
const RADIUS_ON_USE: f32 = -0.5;
const LEAST_RADIUS: f32 = 0.5;
const HEIGHT: f64 = 0.5;
/// Ticks between looks for players, and before one is affected again.
const PERIOD: u32 = 5;
const AGAIN: u32 = 20;
/// What a cloud does of an instant effect.
const INSTANT_SCALE: f64 = 0.5;
/// The alpha of a particle colour, which a custom colour does not have.
const OPAQUE: u32 = 0xff00_0000;
/// Keeps the UUIDs of clouds apart from those of throws.
const SALT: u64 = 0xC10D;

#[derive(Debug, Clone)]
pub(super) struct Cloud {
    owner: Option<EntityId>,
    /// The effects, with their durations already scaled.
    effects: Vec<EffectInstance>,
    age: u32,
    radius: f32,
    /// The age at which each player can be affected again.
    victims: BTreeMap<EntityId, u32>,
}

impl State {
    pub(super) fn leave_cloud(
        &mut self,
        world: &str,
        at: [f64; 3],
        owner: Option<EntityId>,
        potion: &Potion,
    ) {
        let Some(kind) = EntityKind::by_name("area_effect_cloud") else {
            return;
        };
        self.projectiles.made += 1;
        let hash = crate::model::hash_bytes(world.as_bytes()) ^ SALT;
        let uuid = Uuid::from_u64_pair(hash, self.projectiles.made);
        let mut entity = Entity::new(world.to_owned(), uuid, kind, at);
        entity.metadata = vec![
            (RADIUS, MetadataValue::Float(START_RADIUS)),
            (WAITING, MetadataValue::Bool(true)),
            (PARTICLE, MetadataValue::Tint(potion.color | OPAQUE)),
        ];
        let id = self.staged.spawn(&mut self.store, world);
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        let cloud = Cloud {
            owner,
            effects: potion.scaled_effects(),
            age: 0,
            radius: START_RADIUS,
            victims: BTreeMap::new(),
        };
        self.projectiles.clouds.insert(id, cloud);
    }

    /// Shrinks every cloud that a player keeps active and gives its effects to those in it.
    pub(super) fn tick_clouds(&mut self) {
        let clouds: Vec<EntityId> = self.projectiles.clouds.keys().copied().collect();
        for id in clouds {
            let Some(mut cloud) = self.projectiles.clouds.remove(&id) else {
                continue;
            };
            let Some(entity) = self.entities.all.get(&id) else {
                continue;
            };
            if !self.simulates(entity) {
                self.projectiles.clouds.insert(id, cloud);
                continue;
            }
            let (world, at) = (entity.world().clone(), entity.position);
            if self.tick_cloud(&world, at, &mut cloud) {
                if let Some(e) = self.entities.all.get_mut(&id) {
                    if cloud.age == WAIT {
                        e.describe(vec![(WAITING, MetadataValue::Bool(false))]);
                    }
                    if cloud.age >= WAIT {
                        e.describe(vec![(RADIUS, MetadataValue::Float(cloud.radius))]);
                    }
                }
                self.projectiles.clouds.insert(id, cloud);
            } else {
                self.remove_entity(id);
            }
        }
    }

    /// One tick of a cloud at `at`. False once it is gone.
    fn tick_cloud(&mut self, world: &str, at: [f64; 3], cloud: &mut Cloud) -> bool {
        cloud.age += 1;
        if cloud.age >= WAIT + DURATION {
            return false;
        }
        if cloud.age < WAIT {
            return true;
        }
        cloud.radius += RADIUS_PER_TICK;
        if cloud.radius < LEAST_RADIUS {
            return false;
        }
        if !cloud.age.is_multiple_of(PERIOD) {
            return true;
        }
        let age = cloud.age;
        cloud.victims.retain(|_, again| age < *again);
        let body = Aabb::of_entity(at, f64::from(cloud.radius) * 2.0, HEIGHT);
        for player in self.inside(world, at, cloud.radius, &body) {
            if cloud.victims.contains_key(&player) {
                continue;
            }
            cloud.victims.insert(player, age + AGAIN);
            for effect in &cloud.effects {
                if self.deaths.is_dead(player) {
                    break;
                }
                if effect.effect.is_instant() {
                    self.instant(player, cloud.owner, at, effect, INSTANT_SCALE);
                } else {
                    self.affect(player, effect.clone());
                }
            }
            cloud.radius += RADIUS_ON_USE;
            if cloud.radius < LEAST_RADIUS {
                return false;
            }
        }
        true
    }

    /// The players and mobs in the cylinder of a cloud at `at`.
    fn inside(&mut self, world: &str, at: [f64; 3], radius: f32, body: &Aabb) -> Vec<EntityId> {
        let near = self.entities.all.near(world, body);
        let close = |[x, _, z]: [f64; 3]| {
            let apart = (x - at[0]).powi(2) + (z - at[2]).powi(2);
            apart <= f64::from(radius * radius)
        };
        let players = self.players.values().copied().filter(|&p| {
            let hit = self
                .player_box(world, p)
                .is_some_and(|b| body.intersects(&b));
            hit && self
                .activity
                .positions
                .get(&p)
                .is_some_and(|p| close(p.block()))
        });
        let mobs = near.into_iter().filter(|&id| {
            let Some(e) = self.entities.all.get(&id) else {
                return false;
            };
            let size = mob_size(e).filter(|_| close(e.position));
            let hit = size.is_some_and(|(width, height)| {
                body.intersects(&Aabb::of_entity(e.position, width, height))
            });
            hit && self.mob_at(id).is_some()
        });
        players.chain(mobs).collect()
    }
}
