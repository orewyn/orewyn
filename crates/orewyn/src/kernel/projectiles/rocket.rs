//! Firework rockets: lit on a block, from an elytra or out of a crossbow, and burst when their
//! time is over or when they meet something, as vanilla's `FireworkRocketEntity`.

use std::sync::Arc;

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use super::launch::unit;
use super::{Hit, Shot, Thrown, step::Blocks};
use crate::kernel::blocks::side;
use crate::kernel::combat::{Cause, Source, cos, sin};
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand, MetadataValue, SoundCategory, UseOnBlock};

pub(super) const ROCKET: &str = "minecraft:firework_rocket";
/// The metadata indexes of the item, the glider that it is lit on and the angle.
const ITEM: u8 = 8;
const ATTACHED: u8 = 9;
const ANGLED: u8 = 10;
/// The entity event of a burst.
const BURST: i8 = 17;
/// How far a burst hurts, and its damage with one star and for each further one.
const RANGE: f64 = 5.0;
const DAMAGE: (f32, f32) = (7.0, 2.0);
/// How far from the clicked face a rocket starts.
const OFF_FACE: f64 = 0.15;
/// Where the hand that lit it holds a rocket: aside of the glider.
const ASIDE: f64 = 0.5;
/// Keeps the random source of rockets apart from those of the ticks.
const SALT: u64 = 0xF12E;

/// What only rockets keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rocket {
    /// Ticks that it has burnt, and the most that it burns.
    life: u32,
    lifetime: u32,
    /// How many stars burst.
    stars: usize,
    /// It is lit on its owner, who glides.
    attached: bool,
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
            self.count(player, StatType::Used, ROCKET, 1);
            if !creative {
                self.inventory(player).use_one(hotbar);
                self.show_window(player);
            }
            self.swing(player, Hand::Main);
        }
        true
    }

    /// A glider lights the rocket in its hand, which pushes it on. Returns whether it did.
    pub(super) fn boost(
        &mut self,
        player: EntityId,
        hand: Hand,
        hotbar: u8,
        stack: &ItemStack,
    ) -> bool {
        if !self.body(player).stance.gliding {
            return false;
        }
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let Some(at) = self.parts.positions.get(&player).map(|p| p.block()) else {
            return false;
        };
        let uuid = self.players.iter().find(|(_, e)| **e == player);
        let Some(&uuid) = uuid.map(|(uuid, _)| uuid) else {
            return false;
        };
        let (mut rocket, mut metadata) = self.rocket_of(stack);
        rocket.attached = true;
        metadata.push((ATTACHED, MetadataValue::AttachedTo(uuid)));
        if !self.spawn_rocket(&world, player, at, [0.0; 3], rocket, metadata) {
            return false;
        }
        self.count(player, StatType::Used, ROCKET, 1);
        if self.game_mode(player) != GameMode::Creative {
            self.inventory(player).use_one_of(hand, hotbar);
            self.show_window(player);
        }
        true
    }

    fn spawn_rocket(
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
            left_owner: false,
            arrow: None,
            rocket: Some(rocket),
        }));
        let id = self.store.spawn();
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
            match hit {
                Some(Hit::Entity(index)) if targets.get(index).is_some() => {
                    return self.burst(id, world, &shot, rocket);
                }
                Some(Hit::Block(struck)) => {
                    self.hit_block(world, struck, &shot);
                    if rocket.stars > 0 {
                        return self.burst(id, world, &shot, rocket);
                    }
                }
                _ => {}
            }
        }
        rocket.life = rocket.life.saturating_add(1);
        if rocket.life > rocket.lifetime {
            return self.burst(id, world, &shot, rocket);
        }
        shot.rocket = Some(rocket);
        self.keep_shot(id, shot);
    }

    /// Moves a rocket with the glider that it pushes; false when the glider is gone.
    ///
    /// `ponytail:` it meets nothing on the way. Upgrade path: the hit test of the free ones.
    fn follow_glider(&mut self, world: &str, shot: &mut Shot) -> bool {
        let Some(owner) = shot.owner.filter(|o| {
            self.members.get(o).is_some_and(|w| w == world) && !self.deaths.is_dead(*o)
        }) else {
            return false;
        };
        let Some(at) = self.parts.positions.get(&owner).copied() else {
            return false;
        };
        let gliding = self.body(owner).stance.gliding;
        let mut position = at.block();
        if gliding {
            // Vanilla's `getHandHoldingItemAngle` of the main hand.
            let yaw = f64::from((at.yaw + 90.0) * super::launch::RADIANS);
            position[0] += ASIDE * f64::from(cos(yaw));
            position[2] += ASIDE * f64::from(sin(yaw));
        }
        shot.flight.position = position;
        shot.flight.velocity = self.projectiles.inherited(owner, self.tick);
        true
    }

    /// Shows the burst and hurts what is near it, the glider it is lit on in full.
    fn burst(&mut self, id: EntityId, world: &str, shot: &Shot, rocket: Rocket) {
        self.tracking.status(world.to_owned(), id, BURST);
        self.remove_entity(id);
        if rocket.stars == 0 {
            return;
        }
        let extra = u8::try_from(rocket.stars - 1).unwrap_or(u8::MAX);
        let damage = DAMAGE.0 + DAMAGE.1 * f32::from(extra);
        let at = shot.flight.position;
        let body = shot.flight.body().shrunk(-RANGE);
        let carried = shot.owner.filter(|_| rocket.attached);
        let mut hurt: Vec<(EntityId, f32)> = carried.map(|o| (o, damage)).into_iter().collect();
        for &player in self.players.values() {
            let near = self.player_box(world, player);
            if Some(player) == carried || !near.is_some_and(|b| b.intersects(&body)) {
                continue;
            }
            let Some(there) = self.parts.positions.get(&player).map(|p| p.block()) else {
                continue;
            };
            let squared: f64 = (0..3).map(|a| (there[a] - at[a]).powi(2)).sum();
            if squared > RANGE * RANGE || !self.sees(world, at, there, player) {
                continue;
            }
            let share = ((RANGE - squared.sqrt()) / RANGE).max(0.0).sqrt();
            hurt.push((player, damage * super::launch::narrow(share)));
        }
        let data = self.player_settings.combat.clone();
        let Some(kind) = data.and_then(|d| d.kind("fireworks")) else {
            return;
        };
        for (player, amount) in hurt {
            let source = Source {
                cause: shot.owner.map_or(Cause::Environment, |_| Cause::Player),
                position: Some(at),
                ..Source::environment(kind)
            };
            let mut blow = Blow::new(player, source, amount);
            blow.attacker = shot.owner;
            self.strike(blow);
        }
    }

    /// Whether nothing solid is between the burst and the feet or the middle of a player.
    fn sees(&self, world: &str, from: [f64; 3], feet: [f64; 3], player: EntityId) -> bool {
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let Some(physics) = chunks.providers.physics.as_ref() else {
            return false;
        };
        let half = self.player_height(player) / 2.0;
        [0.0, half].into_iter().any(|up| {
            let to = [feet[0], feet[1] + up, feet[2]];
            physics.clip(&Blocks(chunks), from, to).is_none()
        })
    }
}
