//! A shot from the eyes of a mob at a point, as its mind asks for it.

use orewyn_shared::world::mobs::{MobProjectile, MobShot};
use orewyn_shared::world::ticks::TickRandom;

use super::ammo::colour;
use super::enchanted::{ON_FIRE, SHARED};
use super::launch::{SCATTER, unit};
use super::spawn::NewShot;
use super::{Arrow, Enchanted, Thrown};
use crate::kernel::combat::Potion;
use crate::kernel::entities::sizes::living_size;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Metadata, MetadataValue, SoundCategory};

/// The fewest ticks between two shots of one mob, which bounds what a mind puts in the air.
const BETWEEN_SHOTS: u64 = 5;
/// How far below the eyes a shot starts.
const BELOW_EYES: f64 = 0.1;
/// Keeps the random source of these shots apart from that of throws.
const SALT: u64 = 0x0076_6f6c;
/// The metadata index of the blue of a wither skull.
pub(super) const DANGEROUS: u8 = 8;

/// How loud vanilla shoots it.
const fn volume(kind: Thrown) -> f32 {
    match kind {
        Thrown::LargeFireball | Thrown::DragonFireball => 10.0,
        Thrown::WitherSkull | Thrown::BlueWitherSkull | Thrown::ShulkerBullet => 2.0,
        Thrown::BreezeWindCharge => 1.5,
        _ => 1.0,
    }
}

/// The sound of a mob's shot of `kind`: a trident sounds of the drowned that throws it, and
/// an ice ball of the frostbite, not of a player's.
const fn sound_of(kind: Thrown) -> &'static str {
    match kind {
        Thrown::Trident => "entity.drowned.shoot",
        Thrown::IceBall => "entity.frostbite.throw",
        _ => kind.throw_sound(),
    }
}

/// What flies for what a mob shoots.
const fn kind_of(projectile: MobProjectile) -> Thrown {
    match projectile {
        MobProjectile::Arrow => Thrown::Arrow,
        MobProjectile::Snowball => Thrown::Snowball,
        MobProjectile::SmallFireball => Thrown::SmallFireball,
        MobProjectile::LlamaSpit => Thrown::LlamaSpit,
        MobProjectile::Trident => Thrown::Trident,
        MobProjectile::LargeFireball => Thrown::LargeFireball,
        MobProjectile::WitherSkull => Thrown::WitherSkull,
        MobProjectile::BlueWitherSkull => Thrown::BlueWitherSkull,
        MobProjectile::DragonFireball => Thrown::DragonFireball,
        MobProjectile::BreezeWindCharge => Thrown::BreezeWindCharge,
        MobProjectile::ShulkerBullet => Thrown::ShulkerBullet,
        MobProjectile::IceBall => Thrown::IceBall,
    }
}

/// The velocity of a shot the way `way`, which is one block long, with its spread.
fn scattered(way: [f64; 3], shot: &MobShot, random: &mut TickRandom) -> [f64; 3] {
    let scatter = SCATTER * f64::from(shot.spread);
    way.map(|v| (v + scatter * (unit(random) - unit(random))) * f64::from(shot.speed))
}

/// What clients are told of a shot of `kind`, with the potion of a tipped arrow.
fn look(kind: Thrown, potion: Option<&Potion>) -> Vec<Metadata> {
    match kind {
        Thrown::SmallFireball | Thrown::LargeFireball => {
            vec![(SHARED, MetadataValue::Byte(ON_FIRE))]
        }
        Thrown::BlueWitherSkull => vec![(DANGEROUS, MetadataValue::Bool(true))],
        _ => potion.map(colour).into_iter().collect(),
    }
}

impl State {
    /// Shoots from the mob `id` what `shot` says. A shot with a number that no shot can
    /// have is dropped.
    pub(crate) fn mob_shoot(&mut self, id: EntityId, shot: &MobShot) {
        let soon = |&at: &u64| self.tick < at + BETWEEN_SHOTS;
        if !shot.is_valid() || self.entities.shots.get(&id).is_some_and(soon) {
            return;
        }
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let Some((_, height, eyes)) = e.kind.info().and_then(|k| living_size(k.name)) else {
            return;
        };
        let (world, feet) = (e.world().clone(), e.position);
        let height = f64::from(height * e.scale());
        let eyes = f64::from(eyes * e.scale()) - BELOW_EYES;
        let mut start = [feet[0], feet[1] + eyes, feet[2]];
        let goes_for = e.anger.map(|a| a.at);
        let aim = <[f64; 3]>::from(shot.at);
        let way = [0, 1, 2].map(|i| aim[i] - start[i]);
        let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        let kind = kind_of(shot.projectile);
        let Some(entity) = EntityKind::by_name(kind.entity()) else {
            return;
        };
        if !(length.is_finite() && length > 0.0) {
            return;
        }
        // A bullet leaves the middle of the body for whom the mob goes for, and needs one.
        let mut seek = None;
        if kind == Thrown::ShulkerBullet {
            start = [feet[0], feet[1] + height / 2.0, feet[2]];
            seek = goes_for.and_then(|at| self.seek(&world, start, at));
            if seek.is_none() {
                return;
            }
        }
        self.entities.shots.insert(id, self.tick);
        let (made, mut random) = self.next_shot(&world, SALT);
        let mut velocity = scattered(way.map(|v| v / length), shot, &mut random);
        if seek.is_some() {
            velocity = [0.0; 3];
        }
        let arrow = match kind {
            Thrown::Arrow => Some(Arrow {
                enchanted: Enchanted {
                    damage: shot.damage,
                    ..Enchanted::default()
                },
                ..Arrow::default()
            }),
            Thrown::Trident => Some(Arrow::default()),
            _ => None,
        };
        let potion = (kind == Thrown::Arrow)
            .then(|| Potion::asked(&shot.effects))
            .flatten();
        let metadata = look(kind, potion.as_deref());
        let new = NewShot {
            kind,
            entity,
            start,
            velocity,
            metadata,
            owner: Some(id),
            thrower: None,
            left_owner: false,
            arrow,
            rocket: None,
            potion,
            seek,
        };
        self.add_shot(&world, (SALT, made), new);
        self.sound_near(
            &world,
            feet,
            sound_of(kind),
            SoundCategory::Hostile,
            (volume(kind), 1.0),
        );
    }
}
