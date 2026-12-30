//! The roles under which the table indexes its entities.

use orewyn_shared::world::mobs::Life;

use super::Entity;
use crate::kernel::crowding::crowds;
use crate::kernel::entities::saving::is_mob;
use crate::kernel::inventory::blocked::sitting_cat;

/// What a step of the tick asks entities for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// Moves by physics.
    Living,
    /// An item or orb that lies loose.
    Loose,
    /// Thrown, and flying.
    Shot,
    /// Spawned by the cycle.
    Natural,
    /// Has health.
    Wounded,
    /// Has a status effect.
    Affected,
    /// Has an age or love.
    Aging,
    /// Angry at someone.
    Angry,
    /// Picks up what lies loose.
    PicksUp,
    /// Hangs on a leash.
    Leashed,
    /// Carries riders.
    Ridden,
    /// Pushes others and is pushed.
    Crowding,
    /// A mob, which the gauges count.
    Mob,
    /// A sitting cat, which holds a chest shut.
    Seat,
}

pub(super) const ROLES: [Role; 14] = [
    Role::Living,
    Role::Loose,
    Role::Shot,
    Role::Natural,
    Role::Wounded,
    Role::Affected,
    Role::Aging,
    Role::Angry,
    Role::PicksUp,
    Role::Leashed,
    Role::Ridden,
    Role::Crowding,
    Role::Mob,
    Role::Seat,
];

impl Role {
    pub(super) fn holds(self, e: &Entity) -> bool {
        match self {
            Self::Living => e.living.is_some(),
            Self::Loose => e.loose.is_some(),
            Self::Shot => e.shot.is_some(),
            Self::Natural => e.natural.is_some(),
            Self::Wounded => e.wounds.health.is_some(),
            Self::Affected => !e.wounds.effects.is_empty(),
            Self::Aging => e.life != Life::default(),
            Self::Angry => e.anger.is_some(),
            Self::PicksUp => e.gear.as_ref().is_some_and(|g| g.picks_up),
            Self::Leashed => e.leash.is_some(),
            Self::Ridden => !e.riders.is_empty(),
            Self::Crowding => e.has_body() && e.kind.info().is_some_and(|k| crowds(k.name)),
            Self::Mob => e.kind.info().is_some_and(|k| is_mob(k.name)),
            Self::Seat => sitting_cat(e).is_some(),
        }
    }
}

/// The roles of an entity, a bit for each.
pub(super) fn roles_of(e: &Entity) -> u16 {
    let held = ROLES.iter().filter(|r| r.holds(e));
    held.fold(0, |mask, &r| mask | 1 << r as u16)
}
