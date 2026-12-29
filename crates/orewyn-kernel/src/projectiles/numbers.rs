//! What sets the kinds of flight apart.

use super::flight::Flight;

/// The numbers of one kind of flight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Numbers {
    /// The width and height.
    pub(super) size: f64,
    pub(super) gravity: f64,
    /// What a fireball speeds up by each tick, the way it flies.
    pub(super) thrust: f64,
    /// Drag in water; a float in vanilla, as the drag in air is.
    pub(super) water: f32,
    /// Drag in air.
    pub(super) air: f32,
    /// How far below the position the box starts.
    pub(super) sunk: f64,
    pub(super) motion: Motion,
    /// Drops back from an entity that it hits, and flies on.
    pub(super) rebounds: bool,
}

/// The order in which a kind moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Motion {
    /// Falls and slows, then goes.
    Thrown,
    /// Goes, then slows and falls, and sticks in blocks.
    Arrow,
    /// Goes, then slows and falls, and ends where it hits.
    Spit,
    /// Climbs and collides, as a firework rocket does; one shot at an angle flies straight.
    Rocket { angled: bool },
}

const THROWN: Numbers = Numbers {
    size: 0.25,
    gravity: 0.03,
    thrust: 0.0,
    water: 0.8,
    air: AIR,
    sunk: 0.0,
    motion: Motion::Thrown,
    rebounds: false,
};
const ARROW: Numbers = Numbers {
    size: 0.5,
    gravity: 0.05,
    thrust: 0.0,
    water: 0.6,
    air: AIR,
    sunk: 0.0,
    motion: Motion::Arrow,
    rebounds: false,
};
/// A trident is an arrow that water hardly slows.
const TRIDENT: Numbers = Numbers {
    water: 0.99,
    rebounds: true,
    ..ARROW
};
/// A thrown potion falls faster than other thrown things.
const POTION: Numbers = Numbers {
    gravity: 0.05,
    ..THROWN
};
/// A bottle o' enchanting falls faster still.
const BOTTLE: Numbers = Numbers {
    gravity: 0.07,
    ..THROWN
};
/// A wind charge keeps its speed, in air and water.
const WIND: Numbers = Numbers {
    size: 0.3125,
    gravity: 0.0,
    water: 1.0,
    air: 1.0,
    sunk: 0.15,
    ..THROWN
};
/// A shulker bullet goes as it is steered.
const BULLET: Numbers = Numbers {
    size: 0.3125,
    gravity: 0.0,
    water: 1.0,
    air: 1.0,
    ..THROWN
};
/// A small fireball speeds up as it goes, until the drag takes as much as it gains.
const FIREBALL: Numbers = Numbers {
    size: 0.3125,
    gravity: 0.0,
    thrust: 0.1,
    air: 0.95,
    ..THROWN
};
/// The fireball of a ghast is a small one of a whole block.
const LARGE_FIREBALL: Numbers = Numbers {
    size: 1.0,
    ..FIREBALL
};
/// The blue skull of a wither is dragged much more, so it flies slower.
const BLUE_SKULL: Numbers = Numbers {
    air: 0.73,
    ..FIREBALL
};
/// The spit of a llama moves as an arrow does, but sticks nowhere and water ends it.
const SPIT: Numbers = Numbers {
    gravity: 0.06,
    motion: Motion::Spit,
    ..THROWN
};
pub(super) const AIR: f32 = 0.99;
impl Flight {
    /// A thing that was just thrown.
    #[must_use]
    pub const fn thrown(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, THROWN)
    }

    /// A splash or lingering potion that was just thrown.
    #[must_use]
    pub const fn potion(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, POTION)
    }

    /// A bottle o' enchanting that was just thrown.
    #[must_use]
    pub const fn bottle(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, BOTTLE)
    }

    /// An arrow that was just shot.
    #[must_use]
    pub const fn arrow(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, ARROW)
    }

    /// A thrown trident.
    #[must_use]
    pub const fn trident(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, TRIDENT)
    }

    /// A wind charge that was just thrown.
    #[must_use]
    pub const fn wind(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, WIND)
    }

    /// A small fireball that was just shot.
    #[must_use]
    pub const fn fireball(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, FIREBALL)
    }

    /// The fireball that a ghast just shot.
    #[must_use]
    pub const fn large_fireball(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, LARGE_FIREBALL)
    }

    /// The skull that a wither just shot, which is as big and fast as a small fireball.
    #[must_use]
    pub const fn wither_skull(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, FIREBALL)
    }

    /// The blue skull that a wither just shot.
    #[must_use]
    pub const fn blue_wither_skull(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, BLUE_SKULL)
    }

    /// The bullet that a shulker just shot.
    #[must_use]
    pub const fn bullet(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, BULLET)
    }

    /// The spit that a llama just spat.
    #[must_use]
    pub const fn spit(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, SPIT)
    }

    /// A firework rocket that was just lit; `angled` for one out of a crossbow.
    #[must_use]
    pub const fn rocket(position: [f64; 3], velocity: [f64; 3], angled: bool) -> Self {
        let numbers = Numbers {
            size: 0.25,
            motion: Motion::Rocket { angled },
            ..THROWN
        };
        Self::of(position, velocity, numbers)
    }

    const fn of(position: [f64; 3], velocity: [f64; 3], numbers: Numbers) -> Self {
        Self {
            position,
            velocity,
            met: [0.0; 3],
            ticks: 0,
            stuck: false,
            pressed: false,
            wet: false,
            numbers,
        }
    }
}
