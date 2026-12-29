//! A new projectile in the air, whoever sent it: a player, a dispenser or a mob.

use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use super::gateway::Passage;
use super::seek::Seek;
use super::{Arrow, Potion, Shot, Thrown, rocket, step};
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Metadata;

/// What a new projectile is.
pub(super) struct NewShot {
    pub kind: Thrown,
    pub entity: EntityKind,
    pub start: [f64; 3],
    pub velocity: [f64; 3],
    pub metadata: Vec<Metadata>,
    pub owner: Option<EntityId>,
    pub thrower: Option<Uuid>,
    /// It can hit its owner from the start.
    pub left_owner: bool,
    pub arrow: Option<Arrow>,
    pub rocket: Option<rocket::Rocket>,
    pub potion: Option<Box<Potion>>,
    pub seek: Option<Box<Seek>>,
}

impl State {
    /// Numbers the next projectile, and gives it a random source of its own.
    pub(super) fn next_shot(&mut self, stream: u64) -> (u64, TickRandom) {
        self.projectiles.made += 1;
        let made = self.projectiles.made;
        (made, TickRandom::new(&[self.tick, stream, made]))
    }

    /// Puts the projectile of the number `made` into the air of `world`.
    pub(super) fn add_shot(
        &mut self,
        world: &str,
        (stream, made): (u64, u64),
        new: NewShot,
    ) -> EntityId {
        let hash = crate::model::hash_bytes(world.as_bytes()) ^ stream;
        let id = self.staged.spawn(&mut self.store, world);
        let uuid = self.free_uuid(Uuid::from_u64_pair(hash, made).into_bytes(), id);
        let mut entity = Entity::new(world.to_owned(), uuid, new.entity, new.start);
        entity.velocity = new.velocity;
        entity.rotation = step::facing(new.velocity);
        entity.metadata = new.metadata;
        entity.shot = Some(Box::new(Shot {
            kind: new.kind,
            flight: new.kind.flight(new.start, new.velocity),
            owner: new.owner,
            thrower: new.thrower,
            left_owner: new.left_owner,
            calm: new.kind.calm(),
            gateway: Passage::default(),
            arrow: new.arrow,
            rocket: new.rocket,
            potion: new.potion,
            seek: new.seek,
            wait: super::impact::Wait::default(),
        }));
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        id
    }
}
