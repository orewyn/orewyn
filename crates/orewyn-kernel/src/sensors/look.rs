//! What one mob learns of those around it.

use orewyn_shared::world::physics::{BlockReader, Physics};
use orewyn_shared::world::sensors::{MAX_SENSED, SenseQuery, Sensed, Senses};

use super::rules;
use super::world::{Crowd, Living};
use crate::kernel::movement::Loaded;
use crate::kernel::store::EntityId;
use crate::kernel::worlds::EntityKey;

/// The blocks that a line of sight runs through.
pub(super) struct Ground<'a> {
    pub physics: Option<&'a dyn Physics>,
    pub blocks: Loaded<'a>,
}

impl Ground<'_> {
    pub(super) fn open(&self, from: [f64; 3], to: [f64; 3]) -> bool {
        let blocks: &dyn BlockReader = &self.blocks;
        rules::in_sight(from, to)
            && self
                .physics
                .is_none_or(|p| p.clip(blocks, from.into(), to.into()).is_none())
    }
}

/// Who asks.
pub(super) struct Asker<'a> {
    pub id: EntityId,
    pub mob: &'a Living,
    pub plugin: &'a str,
    /// The world of the mob, which its entity number belongs to.
    pub world: &'a str,
}

impl Asker<'_> {
    fn number(&self, owner: Option<&EntityKey>) -> Option<u32> {
        owner
            .filter(|k| k.plugin == self.plugin && k.world == self.world)
            .map(|k| k.number)
    }

    /// What the mob knows of `other`.
    fn sensed(&self, ground: &Ground<'_>, query: &SenseQuery, other: &Living) -> Sensed {
        let range = f64::from(query.follow_range);
        let target = query.attack_target == Some(other.uuid.as_u128());
        let shows = (!target).then(|| other.looks.visibility(self.mob.kind));
        let far = rules::squared(self.mob.feet, other.feet);
        let visible = !other.dead
            && rules::can_be_seen(other.mode, other.kind, &other.looks)
            && rules::in_range(far, range, shows)
            && ground.open(self.mob.eye(), other.eye());
        Sensed {
            uuid: other.uuid.as_u128(),
            kind: other.kind.to_owned(),
            number: self.number(other.owner.as_ref()),
            position: other.feet.into(),
            visible,
            attackable: visible && rules::can_be_attacked(other.mode),
        }
    }

    /// The two lists of vanilla's sensors, each from the nearest.
    pub(super) fn senses(&self, crowd: &Crowd, ground: &Ground<'_>, query: &SenseQuery) -> Senses {
        let range = f64::from(query.follow_range);
        let mut near: Vec<(f64, &Living)> = crowd
            .around(self.id, self.mob, range)
            .into_iter()
            .map(|other| (rules::squared(self.mob.feet, other.feet), other))
            .collect();
        // A stable sort: of two at the same distance, the older entity comes first.
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut senses = Senses::default();
        for (far, other) in near {
            let boxed =
                !other.dead && other.touches(self.mob, range) && senses.entities.len() < MAX_SENSED;
            let player = other
                .mode
                .is_some_and(|m| m != crate::model::GameMode::Spectator)
                && far < range * range
                && senses.players.len() < MAX_SENSED;
            if !boxed && !player {
                continue;
            }
            let seen = self.sensed(ground, query, other);
            if boxed {
                senses.entities.push(seen.clone());
            }
            if player {
                senses.players.push(seen);
            }
        }
        senses
    }
}
