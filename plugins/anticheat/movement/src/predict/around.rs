//! What a player touches at a position: the materials of the blocks of its
//! body and of those under its feet, joined into one answer.

use alloc::vec::Vec;

use super::material::{FRICTION, Material};
use super::{Space, Span, cell};

/// Half the width of a player, and its height standing.
const HALF: f64 = 0.3;
const HEIGHT: f64 = 1.8;
/// How far below the feet the block lies that a player walks on.
const BELOW: f64 = 0.51;
/// How far above a surface a player may be and still count as in the fluid.
const SURFACE: f64 = 0.01;
/// How far below a surface the feet surely are in the fluid.
const DEEP: f64 = 0.05;

/// What a player touches. Where blocks differ it holds what helps most.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts about a place"
)]
pub struct Around {
    /// The least and the greatest friction under the feet.
    pub friction: Span,
    /// The greatest speed factor.
    pub speed: f64,
    /// The least and the greatest jump factor.
    pub jump: Span,
    /// The greatest bounce under the feet.
    pub bounce: f64,
    /// The feet are in something to climb.
    pub climb: bool,
    /// Something holds the player back.
    pub slows: bool,
    /// Something here is not predicted.
    pub unknown: bool,
    /// The body is in water.
    pub water: bool,
    /// The body is in lava.
    pub lava: bool,
    /// The feet are so far under a surface that the client surely swims.
    pub deep: bool,
}

impl Default for Around {
    fn default() -> Self {
        Self {
            friction: Span::of(FRICTION),
            speed: 1.0,
            jump: Span::of(1.0),
            bounce: 0.0,
            climb: false,
            slows: false,
            unknown: false,
            water: false,
            lava: false,
            deep: false,
        }
    }
}

impl Around {
    /// Looks around the feet of a player. `None` when a chunk is not loaded.
    pub fn at(space: &mut impl Space, feet: [f64; 3]) -> Option<Self> {
        let cells = cells(feet);
        let found = space.materials(&cells)?;
        if found.iter().all(|m| *m == Material::PLAIN) {
            return Some(Self::default());
        }
        let ground = cell(feet[1] - BELOW);
        let own = feet.map(cell);
        let mut around = Self::default();
        let mut under: Option<(Span, Span, f64)> = None;
        for (at, m) in cells.iter().zip(&found) {
            around.unknown |= m.unknown;
            around.slows |= m.slows;
            around.climb |= m.climb && *at == own;
            if at[1] == ground {
                let (friction, jump, speed) =
                    under.unwrap_or_else(|| (Span::of(m.friction), Span::of(m.jump), m.speed));
                under = Some((
                    friction.with(m.friction),
                    jump.with(m.jump),
                    speed.max(m.speed),
                ));
                around.bounce = around.bounce.max(m.bounce);
            }
            if let Some(f) = m
                .fluid
                .filter(|f| at[1] >= own[1] && feet[1] < f64::from(at[1]) + f.height + SURFACE)
            {
                around.water |= !f.lava;
                around.lava |= f.lava;
                around.deep |= feet[1] + DEEP < f64::from(at[1]) + f.height
                    && at[0] == own[0]
                    && at[2] == own[2];
            }
        }
        if let Some((friction, jump, speed)) = under {
            (around.friction, around.jump, around.speed) = (friction, jump, speed);
        }
        Some(around)
    }

    /// The body is in a fluid.
    #[must_use]
    pub const fn fluid(&self) -> bool {
        self.water || self.lava
    }
}

/// The blocks that a standing player touches, and those under its feet.
fn cells([x, y, z]: [f64; 3]) -> Vec<[i32; 3]> {
    let columns = |v: f64| cell(v - HALF)..=cell(v + HALF);
    let mut all = Vec::with_capacity(16);
    for by in cell(y - BELOW)..=cell(y + HEIGHT) {
        for bz in columns(z) {
            all.extend(columns(x).map(|bx| [bx, by, bz]));
        }
    }
    all
}
