//! Firework rockets: lit on a block, from an elytra or out of a crossbow, and burst when their time
//! is over or when they meet something, as vanilla does.

use std::sync::Arc;

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use super::gateway::Passage;
use super::impact::{Impacted, Met};
use super::launch::unit;
use super::{Hit, Shot, Thrown, step::Blocks};
use crate::kernel::blocks::side;
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{Hand, MetadataValue, SoundCategory, UseOnBlock};

pub(super) const ROCKET: &str = "minecraft:firework_rocket";
/// The metadata indexes of the item and the angle.
const ITEM: u8 = 8;
pub(super) const ANGLED: u8 = 10;
/// How far from the clicked face a rocket starts.
const OFF_FACE: f64 = 0.15;
/// Keeps the random source of rockets apart from those of the ticks.
const SALT: u64 = 0xF12E;

/// What only rockets keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rocket {
    /// Ticks that it has burnt, and the most that it burns.
    pub(super) life: u32,
    pub(super) lifetime: u32,
    /// How many stars burst.
    pub(super) stars: usize,
    /// It is lit on its owner, who glides.
    pub(super) attached: bool,
}

/// How long a rocket of `flight` charges of gunpowder burns.
fn lifetime(flight: u8, random: &mut TickRandom) -> u32 {
    let extra = random.next_u64() % 6 + random.next_u64() % 7;
    10 * (u32::from(flight) + 1) + u32::try_from(extra).unwrap_or(0)
}

/// The velocity of a rocket that is lit on a block.
fn rising(random: &mut TickRandom) -> [f64; 3] {
    let mut drift = || 0.002_297 * (unit(random) - unit(random));
    [drift(), 0.05, drift()]
}

impl State {
    /// What the item says of a rocket: its burn and the metadata that shows it.
    pub(super) fn rocket_of(&mut self, stack: &ItemStack) -> (Rocket, Vec<(u8, MetadataValue)>) {
        let format = self.inventories.data.format.as_ref();
        let (flight, stars) = format.map_or((1, 0), |f| f.fireworks(&stack.components));
        self.projectiles.made += 1;
        let mut random = TickRandom::new(&[self.tick, SALT, self.projectiles.made]);
        let rocket = Rocket {
            life: 0,
            lifetime: lifetime(flight, &mut random),
            stars,
            attached: false,
        };
        let mut shown = stack.clone();
        shown.count = 1;
        (rocket, vec![(ITEM, MetadataValue::Item(shown))])
    }

    /// Lights the rocket in the main hand on the face of the block that a player clicked;
    /// false for any other item, and while the player glides.
    pub(crate) fn light_on_block(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        stack: &ItemStack,
        creative: bool,
    ) -> bool {
        if stack.kind.name != ROCKET || self.body(player).stance.gliding {
            return false;
        }
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let out = side(used.face).from([0; 3]);
        let at: [f64; 3] = std::array::from_fn(|a| {
            f64::from(used.block[a]) + f64::from(used.cursor[a]) + OFF_FACE * f64::from(out[a])
        });
        let (rocket, metadata) = self.rocket_of(stack);
        let mut random = TickRandom::new(&[self.tick, SALT, self.projectiles.made, 1]);
        let velocity = rising(&mut random);
        if self.spawn_rocket(&world, player, at, velocity, rocket, metadata) {
            self.used(player, ROCKET);
            if !creative {
                self.inventory(player).use_one(hotbar);
                self.show_window(player);
            }
            self.swing(player, Hand::Main);
        }
        true
    }

    pub(super) fn spawn_rocket(
        &mut self,
        world: &str,
        owner: EntityId,
        at: [f64; 3],
        velocity: [f64; 3],
        rocket: Rocket,
        metadata: Vec<(u8, MetadataValue)>,
    ) -> bool {
        let Some(kind) = EntityKind::by_name(Thrown::Rocket.entity()) else {
            return false;
        };
        let made = self.projectiles.made;
        let hash = crate::model::hash_bytes(world.as_bytes()) ^ SALT;
        let uuid = Uuid::from_u64_pair(hash, made);
        let mut entity = Entity::new(world.to_owned(), uuid, kind, at);
        entity.velocity = velocity;
        entity.metadata = metadata;
        entity.shot = Some(Box::new(Shot {
            kind: Thrown::Rocket,
            flight: super::Flight::rocket(at, velocity, false),
            owner: Some(owner),
            thrower: self.uuid_of(owner),
            left_owner: false,
            calm: 0,
            gateway: Passage::default(),
            arrow: None,
            rocket: Some(rocket),
            potion: None,
            seek: None,
            wait: super::impact::Wait::default(),
        }));
        let id = self.staged.spawn(&mut self.store, world);
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        let sound = "entity.firework_rocket.launch";
        self.sound_near(world, at, sound, SoundCategory::Ambient, (3.0, 1.0));
        true
    }

    /// The metadata of a rocket that a crossbow shot.
    pub(super) fn angled_rocket(
        &mut self,
        stack: &ItemStack,
    ) -> (Rocket, Vec<(u8, MetadataValue)>) {
        let (rocket, mut metadata) = self.rocket_of(stack);
        metadata.push((ANGLED, MetadataValue::Bool(true)));
        (rocket, metadata)
    }

    pub(super) fn step_rocket(&mut self, id: EntityId, world: &str, mut shot: Box<Shot>) {
        let Some(mut rocket) = shot.rocket else {
            return;
        };
        if rocket.attached {
            if !self.follow_glider(world, &mut shot) {
                return self.remove_entity(id);
            }
        } else {
            let Some(chunks) = self.chunks.get(world) else {
                return;
            };
            let Some(physics) = chunks.providers.physics.as_ref().map(Arc::clone) else {
                return;
            };
            let in_the_way = self.in_the_way(world, &shot);
            let (targets, boxes): (Vec<EntityId>, Vec<Aabb>) = in_the_way.into_iter().unzip();
            let Some(chunks) = self.chunks.get(world) else {
                return;
            };
            let hit = shot.flight.advance(&Blocks(chunks), &*physics, &boxes);
            shot.left_owner |= !self.near_owner(world, &shot);
            let met = match hit {
                Some(Hit::Entity(index)) => targets.get(index).copied().map(Met::Entity),
                Some(Hit::Block(struck)) if rocket.stars > 0 => Some(Met::Block(struck)),
                Some(Hit::Block(struck)) => {
                    self.hit_block(world, id, struck, &shot);
                    None
                }
                None => None,
            };
            if let Some(met) = met {
                let impacted = Impacted::Shot {
                    id,
                    world: world.to_owned(),
                    shot,
                    met,
                    before: [0.0; 3],
                };
                if let Some(impacted) = self.ask_impact(impacted) {
                    self.do_impact(impacted);
                }
                return;
            }
        }
        rocket.life = rocket.life.saturating_add(1);
        if rocket.life > rocket.lifetime {
            return self.burst_rocket(id, world, &shot, rocket);
        }
        shot.rocket = Some(rocket);
        self.keep_shot(id, shot);
    }
}
