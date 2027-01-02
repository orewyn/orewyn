//! What a thrown thing does where it ends.

use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use super::launch::{narrow, unit};
use super::{Shot, Thrown};
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::events::wire::{Teleport, TeleportCause};
use crate::kernel::melee::Projectile;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;
use crate::model::{MetadataValue, SoundCategory};

/// The entity event of a snowball, an ice ball or an egg that bursts.
const BURST: i8 = 3;
/// The metadata index of the age flag of an animal.
const BABY: u8 = 16;
/// The damage of an ice ball for each block a tick that it flies, as vanilla's `IceBall`.
const ICE: f32 = 1.3;
/// What a snowball does to a blaze, as vanilla's `Snowball`.
const BLAZE: f32 = 3.0;
/// What the spit of a llama does, as vanilla's `LlamaSpit`.
const SPIT: f32 = 1.0;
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
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        let at = shot.flight.position;
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        let bumps = shot.potion.is_none();
        let spit = shot.kind == Thrown::LlamaSpit;
        // Vanilla's spit does nothing without a living owner.
        if let Some(target) = target.filter(|_| bumps && (!spit || shot.owner.is_some())) {
            let kind = if spit { "spit" } else { "thrown" };
            let amount = self.thrown_damage(shot, target);
            let thrown = Projectile {
                attacker: shot.owner,
                direct: Some(shot.kind.entity()),
                velocity: shot.flight.velocity,
                kind,
                amount,
                knocks_back: shot.kind == Thrown::Snowball,
                shove: None,
            };
            self.projectile_hit(target, &thrown);
            // A thrown thing does a cart no damage, but it wobbles. Spit does it some.
            self.harm_vehicle(&world, target, Harm::hit(amount, shot.owner));
            self.hit_crystal(&world, target, shot.owner);
            self.hit_hanging(&world, target, shot.owner, false);
        }
        if shot.kind == Thrown::IceBall {
            self.shatter(&world, at, &mut random);
        }
        match shot.kind {
            Thrown::Snowball | Thrown::IceBall => self.tracking.status(world.clone(), id, BURST),
            Thrown::Egg => {
                self.tracking.status(world.clone(), id, BURST);
                let variant = self.chick_of(id);
                self.hatch(&world, at, variant.as_deref(), &mut random);
            }
            Thrown::EnderPearl => self.pearl(&world, shot, before, &mut random),
            Thrown::SplashPotion | Thrown::LingeringPotion => {
                self.burst(&world, shot, target);
            }
            // These have a hit of their own.
            Thrown::Arrow
            | Thrown::Trident
            | Thrown::WindCharge
            | Thrown::BreezeWindCharge
            | Thrown::Rocket
            | Thrown::ExperienceBottle
            | Thrown::SmallFireball
            | Thrown::LargeFireball
            | Thrown::WitherSkull
            | Thrown::BlueWitherSkull
            | Thrown::DragonFireball
            | Thrown::ShulkerBullet
            | Thrown::LlamaSpit => {}
        }
        self.remove_entity(id);
    }

    /// What a thrown thing without a hit of its own does to `target`.
    fn thrown_damage(&self, shot: &Shot, target: EntityId) -> f32 {
        match shot.kind {
            Thrown::LlamaSpit => SPIT,
            Thrown::IceBall => {
                let speed = shot
                    .flight
                    .velocity
                    .iter()
                    .map(|v| v * v)
                    .sum::<f64>()
                    .sqrt();
                (narrow(speed) * ICE).ceil()
            }
            Thrown::Snowball => {
                let kind = self.entities.all.get(&target).and_then(|e| e.kind.info());
                if kind.is_some_and(|k| k.name == "blaze") {
                    BLAZE
                } else {
                    0.0
                }
            }
            _ => 0.0,
        }
    }

    /// The sound of an ice ball that breaks. A snowball makes none.
    fn shatter(&mut self, world: &str, at: [f64; 3], random: &mut TickRandom) {
        let pitch = 0.4 / (narrow(unit(random)) * 0.4 + 0.8);
        let name = "entity.ice_ball.break";
        self.sound_near(world, at, name, SoundCategory::Neutral, (0.5, pitch));
    }

    /// The variant of the chicks of the egg `id`, as its item says; `None` for the usual.
    fn chick_of(&self, id: EntityId) -> Option<Vec<u8>> {
        let shown = &self.entities.all.get(&id)?.metadata;
        shown.iter().find_map(|(_, value)| match value {
            MetadataValue::Item(egg) => egg.chick_data(),
            _ => None,
        })
    }

    /// One egg in eight hatches a chick, and one of those in 32 four of them.
    fn hatch(
        &mut self,
        world: &str,
        at: [f64; 3],
        variant: Option<&[u8]>,
        random: &mut TickRandom,
    ) {
        if unit(random) >= 1.0 / 8.0 {
            return;
        }
        let chicks = if unit(random) < 1.0 / 32.0 { 4 } else { 1 };
        let baby = vec![(BABY, MetadataValue::Bool(true))];
        for _ in 0..chicks {
            let chick = self.spawn_from_hit(world, "chicken", at, baby.clone(), random);
            if let Some((id, variant)) = chick.zip(variant) {
                self.wear(id, "chicken", variant.to_vec());
            }
        }
    }

    fn spawn_from_hit(
        &mut self,
        world: &str,
        kind: &str,
        at: [f64; 3],
        metadata: Vec<(u8, MetadataValue)>,
        random: &mut TickRandom,
    ) -> Option<EntityId> {
        let kind = EntityKind::by_name(kind)?;
        let uuid = Uuid::from_u64_pair(random.next_u64(), random.next_u64());
        let mut entity = Entity::new(world.to_owned(), uuid, kind, at);
        entity.metadata = metadata;
        let id = self.staged.spawn(&mut self.store, world);
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        Some(id)
    }

    /// Takes the thrower to where the pearl was before the tick of its hit, and hurts them.
    fn pearl(&mut self, world: &str, shot: &Shot, before: [f64; 3], random: &mut TickRandom) {
        // ponytail: a thrower who is in another world by now stays there.
        let Some(owner) = shot.owner.filter(|o| {
            self.members.get(o).is_some_and(|w| w == world) && !self.deaths.is_dead(*o)
        }) else {
            return;
        };
        let Some(at) = self.activity.positions.get(&owner).copied() else {
            return;
        };
        if unit(random) < f64::from(0.05_f32) {
            self.spawn_from_hit(world, "endermite", at.block(), Vec::new(), random);
        }
        let to = Teleport {
            world: world.to_owned(),
            position: before,
            rotation: [at.yaw, at.pitch],
            cause: TeleportCause::EnderPearl,
            moves: false,
            seamless: false,
        };
        self.ask_teleport(owner, to);
    }

    /// Takes away the pearls that a player has in the air, so that none of them brings it
    /// back after its death.
    pub(crate) fn vanish_pearls(&mut self, owner: EntityId) {
        let pearls: Vec<EntityId> = self
            .entities
            .all
            .iter()
            .filter(|(_, e)| {
                let shot = e.shot.as_ref();
                shot.is_some_and(|s| s.kind == Thrown::EnderPearl && s.owner == Some(owner))
            })
            .map(|(&id, _)| id)
            .collect();
        for id in pearls {
            self.remove_entity(id);
        }
    }
}
