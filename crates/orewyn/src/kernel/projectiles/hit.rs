//! What a thrown thing does where it ends.

use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use super::launch::unit;
use super::{Shot, Thrown};
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::melee::Projectile;
use crate::kernel::minecart::Harm;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{MetadataValue, SoundCategory};

/// The entity event of a snowball or an egg that bursts.
const BURST: i8 = 3;
/// The metadata index of the age flag of an animal.
const BABY: u8 = 16;
/// Keeps the random source of hits apart from those of the ticks.
const SALT: u64 = 0x417;

impl State {
    /// Ends the flight of `id`: `before` is where it was at the start of the tick, and
    /// `target` what it hit, if not a block.
    pub(super) fn hit(
        &mut self,
        id: EntityId,
        shot: &Shot,
        before: [f64; 3],
        target: Option<EntityId>,
    ) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world.clone()) else {
            return;
        };
        let at = shot.flight.position;
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        let bumps = shot.potion.is_none();
        if let Some(target) = target.filter(|t| bumps && self.members.contains_key(t)) {
            let thrown = Projectile {
                attacker: shot.owner,
                velocity: shot.flight.velocity,
                kind: "thrown",
                amount: 0.0,
                knocks_back: shot.kind == Thrown::Snowball,
                shove: None,
            };
            self.projectile_hit(target, &thrown);
        }
        // A thrown thing does a cart no damage, but it wobbles.
        let cart = target.and_then(|t| self.tracking.cart_number(&world, t.0));
        if let Some(number) = cart.filter(|_| bumps) {
            self.damage_cart(&world, number, Harm::hit(0.0, shot.owner));
        }
        match shot.kind {
            Thrown::Snowball => self.tracking.status(world.clone(), id, BURST),
            Thrown::Egg => {
                self.tracking.status(world.clone(), id, BURST);
                self.hatch(&world, at, &mut random);
            }
            Thrown::EnderPearl => self.pearl(&world, shot, before, &mut random),
            Thrown::SplashPotion | Thrown::LingeringPotion => {
                self.burst(&world, shot, target);
            }
            // An arrow has a hit of its own.
            Thrown::Arrow | Thrown::Trident | Thrown::WindCharge | Thrown::Rocket => {}
        }
        self.remove_entity(id);
    }

    /// One egg in eight hatches a chick, and one of those in 32 four of them.
    fn hatch(&mut self, world: &str, at: [f64; 3], random: &mut TickRandom) {
        if unit(random) >= 1.0 / 8.0 {
            return;
        }
        let chicks = if unit(random) < 1.0 / 32.0 { 4 } else { 1 };
        let baby = vec![(BABY, MetadataValue::Bool(true))];
        for _ in 0..chicks {
            self.spawn_from_hit(world, "chicken", at, baby.clone(), random);
        }
    }

    fn spawn_from_hit(
        &mut self,
        world: &str,
        kind: &str,
        at: [f64; 3],
        metadata: Vec<(u8, MetadataValue)>,
        random: &mut TickRandom,
    ) {
        let Some(kind) = EntityKind::by_name(kind) else {
            return;
        };
        let uuid = Uuid::from_u64_pair(random.next_u64(), random.next_u64());
        let mut entity = Entity::new(world.to_owned(), uuid, kind, at);
        entity.metadata = metadata;
        let id = self.store.spawn();
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
    }

    /// Takes the thrower to where the pearl was before the tick of its hit, and hurts them.
    fn pearl(&mut self, world: &str, shot: &Shot, before: [f64; 3], random: &mut TickRandom) {
        // ponytail: a thrower who is in another world by now stays there.
        let Some(owner) = shot.owner.filter(|o| {
            self.members.get(o).is_some_and(|w| w == world) && !self.deaths.is_dead(*o)
        }) else {
            return;
        };
        let Some(at) = self.parts.positions.get(&owner).copied() else {
            return;
        };
        if unit(random) < f64::from(0.05_f32) {
            self.spawn_from_hit(world, "endermite", at.block(), Vec::new(), random);
        }
        self.apply_client(
            owner,
            crate::kernel::worlds::ClientOp::Teleport {
                position: before,
                rotation: [at.yaw, at.pitch],
            },
        );
        self.pearl_landed(owner);
        self.sound_near(
            world,
            before,
            "entity.player.teleport",
            SoundCategory::Player,
            (1.0, 1.0),
        );
    }
}
