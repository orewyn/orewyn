//! The calls of the crafting grid, the smithing table, the anvil, the grindstone, the loom and
//! the cartography table.

use alloc::string::String;
use alloc::vec::Vec;

use super::super::blocks::{pos, with_level};
use super::{held, items, one, packed};
use crate::blocks::{Charted, Forging};
use crate::handles::PlayerHandle;
use crate::world::exports::orewyn::block::station as t;
use crate::world::host::types::handles::{PlayerHandle as WitPlayer, WorldHandle as WitWorld};

/// `craft` of the station export.
///
/// # Errors
///
/// As for [`smelt`](super::smelt).
pub fn craft(
    world: WitWorld,
    seed: u64,
    grid: &[u8],
    width: u8,
) -> Result<Option<t::Crafted>, String> {
    let mut cells = alloc::vec![None; usize::from(width) * usize::from(width)];
    for (cell, item) in items(grid)? {
        if let Some(to) = cells.get_mut(usize::from(cell)) {
            *to = Some(item);
        }
    }
    let answer = with_level(world, seed, |inst, ctx, level| {
        inst.craft(ctx, level, &cells)
    })?;
    answer
        .map(|made| {
            let mut remainders = Vec::new();
            for (cell, item) in &made.remainders {
                remainders.extend(packed(*cell, item)?);
            }
            Ok(t::Crafted {
                becomes: packed(0, &made.becomes)?,
                remainders,
            })
        })
        .transpose()
}

/// `smith` of the station export.
///
/// # Errors
///
/// As for [`smelt`](super::smelt).
pub fn smith(world: WitWorld, seed: u64, at: u64, bytes: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let held = held(bytes)?;
    let answer = with_level(world, seed, |inst, ctx, level| {
        inst.smith(ctx, level, pos(at), &held)
    })?;
    answer.map(|item| packed(0, &item)).transpose()
}

/// `forge` of the station export.
///
/// # Errors
///
/// As for [`smelt`](super::smelt).
#[expect(
    clippy::too_many_arguments,
    reason = "the arguments of the WIT function"
)]
pub fn forge(
    world: WitWorld,
    seed: u64,
    at: u64,
    player: WitPlayer,
    creative: bool,
    input: &[u8],
    addition: &[u8],
    name: String,
) -> Result<Option<t::Forged>, String> {
    let forging = Forging {
        player: PlayerHandle::from_wit(player),
        creative,
        input: one(input)?,
        addition: items(addition)?.into_iter().next().map(|i| i.1),
        name,
    };
    let answer = with_level(world, seed, |inst, ctx, level| {
        inst.forge(ctx, level, pos(at), &forging)
    })?;
    answer
        .map(|f| {
            Ok(t::Forged {
                becomes: packed(0, &f.becomes)?,
                levels: f.levels,
                used: f.used,
            })
        })
        .transpose()
}

/// `grind` of the station export.
///
/// # Errors
///
/// As for [`smelt`](super::smelt).
pub fn grind(
    world: WitWorld,
    seed: u64,
    at: u64,
    bytes: &[u8],
) -> Result<Option<t::Ground>, String> {
    let held = held(bytes)?;
    let answer = with_level(world, seed, |inst, ctx, level| {
        inst.grind(ctx, level, pos(at), &held)
    })?;
    answer
        .map(|g| {
            Ok(t::Ground {
                becomes: packed(0, &g.becomes)?,
                experience: g.experience,
            })
        })
        .transpose()
}

/// `weave` of the station export.
///
/// # Errors
///
/// As for [`smelt`](super::smelt).
pub fn weave(
    world: WitWorld,
    seed: u64,
    at: u64,
    bytes: &[u8],
    pattern: &str,
) -> Result<Option<Vec<u8>>, String> {
    let held = held(bytes)?;
    let answer = with_level(world, seed, |inst, ctx, level| {
        inst.weave(ctx, level, pos(at), &held, pattern)
    })?;
    answer.map(|item| packed(0, &item)).transpose()
}

/// `chart` of the station export.
///
/// # Errors
///
/// As for [`smelt`](super::smelt).
pub fn chart(
    world: WitWorld,
    seed: u64,
    at: u64,
    bytes: &[u8],
) -> Result<Option<t::Charted>, String> {
    let held = held(bytes)?;
    let answer = with_level(world, seed, |inst, ctx, level| {
        inst.chart(ctx, level, pos(at), &held)
    })?;
    Ok(answer.map(|charted| match charted {
        Charted::Copy => t::Charted::Copy,
        Charted::Scale => t::Charted::Scale,
        Charted::Lock => t::Charted::Lock,
    }))
}
