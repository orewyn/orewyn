//! The export of `orewyn:block/station`: the questions of the claimed station blocks.

mod work;

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::blocks::{pos, with_level};
pub use work::{chart, forge, grind, smith, weave};

use crate::blocks::{Beacon, ContainerFill, Gift, Nearby};
use crate::handles::PlayerHandle;
use crate::items::Item;
use crate::items::{pack, unpack};
use crate::loot::ContainerLoot;
use crate::world::exports::orewyn::block::station as t;
use crate::world::host::types::handles::{PlayerHandle as WitPlayer, WorldHandle as WitWorld};

/// The items of a packed list, by slot.
fn items(bytes: &[u8]) -> Result<Vec<(u8, Item)>, String> {
    unpack(bytes).map_err(|e| e.to_string())
}

fn one(bytes: &[u8]) -> Result<Item, String> {
    let item = items(bytes)?.into_iter().next();
    item.map(|i| i.1)
        .ok_or_else(|| "the instance sent no item".to_string())
}

/// The items of a packed list, each at its own of the first `N` slots.
fn held<const N: usize>(bytes: &[u8]) -> Result<[Option<Item>; N], String> {
    let mut held: [Option<Item>; N] = [const { None }; N];
    for (slot, item) in items(bytes)? {
        if let Some(to) = held.get_mut(usize::from(slot)) {
            *to = Some(item);
        }
    }
    Ok(held)
}

fn packed(slot: u8, item: &Item) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    pack(&mut out, slot, Some(item)).map_err(|e| e.to_string())?;
    Ok(out)
}

/// `smelt` of the station export.
///
/// # Errors
///
/// When the plugin has not been initialised, or an item does not read or pack.
pub fn smelt(
    world: WitWorld,
    seed: u64,
    at: u64,
    input: &[u8],
) -> Result<Option<t::Smelted>, String> {
    let input = one(input)?;
    let answer = with_level(world, seed, |inst, ctx, level| {
        inst.smelt(ctx, level, pos(at), &input)
    })?;
    answer
        .map(|s| {
            Ok(t::Smelted {
                becomes: packed(0, &s.becomes)?,
                time: s.time,
                experience: s.experience,
            })
        })
        .transpose()
}

/// `craft` of the station export.
///
/// # Errors
///
/// As for [`smelt`].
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

/// `brew` of the station export.
///
/// # Errors
///
/// As for [`smelt`].
pub fn brew(
    world: WitWorld,
    seed: u64,
    at: u64,
    ingredient: &[u8],
    bottles: &[u8],
) -> Result<Option<t::Brewed>, String> {
    let ingredient = one(ingredient)?;
    let held = held(bottles)?;
    let answer = with_level(world, seed, |inst, ctx, level| {
        inst.brew(ctx, level, pos(at), &ingredient, &held)
    })?;
    let Some(brewed) = answer else {
        return Ok(None);
    };
    let mut out = Vec::new();
    for (slot, item) in (0..).zip(&brewed.bottles) {
        if let Some(item) = item {
            out.extend(packed(slot, item)?);
        }
    }
    Ok(Some(t::Brewed {
        bottles: out,
        time: brewed.time,
    }))
}

/// `offers` of the station export.
///
/// # Errors
///
/// As for [`smelt`].
pub fn offers(
    world: WitWorld,
    seed: u64,
    at: u64,
    player: WitPlayer,
    item: &[u8],
    enchanting: u32,
) -> Result<Vec<Option<t::Offer>>, String> {
    let item = one(item)?;
    let player = PlayerHandle::from_wit(player);
    let offers = with_level(world, seed, |inst, ctx, level| {
        inst.enchant_offers(ctx, level, pos(at), player, &item, enchanting)
    })?;
    offers
        .into_iter()
        .map(|offer| {
            offer
                .map(|o| {
                    Ok(t::Offer {
                        needs: o.needs,
                        levels: o.levels,
                        lapis: o.lapis,
                        becomes: packed(0, &o.becomes)?,
                    })
                })
                .transpose()
        })
        .collect()
}

fn near(players: &[t::Nearby]) -> Vec<Nearby> {
    let near = |p: &t::Nearby| Nearby {
        player: PlayerHandle::from_wit(p.player),
        feet: [p.x, p.y, p.z].into(),
        wet: p.wet,
    };
    players.iter().map(near).collect()
}

fn gifts(gifts: Vec<Gift>) -> Vec<t::Gift> {
    let wit = |g: Gift| t::Gift {
        player: g.player.to_wit(),
        effect: g.effect,
        amplifier: g.amplifier,
        duration: g.duration,
    };
    gifts.into_iter().map(wit).collect()
}

/// `beacon` of the station export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn beacon(
    world: WitWorld,
    seed: u64,
    at: u64,
    beacon: &Beacon,
    players: &[t::Nearby],
) -> Result<Vec<t::Gift>, String> {
    let players = near(players);
    with_level(world, seed, |inst, ctx, level| {
        inst.beacon(ctx, level, pos(at), beacon, &players)
    })
    .map(gifts)
}

/// `fill-loot` of the station export.
///
/// # Errors
///
/// As for [`beacon`].
pub fn fill_loot(
    world: WitWorld,
    seed: u64,
    at: u64,
    vehicle: Option<String>,
    opener: Option<WitPlayer>,
    asked: t::ContainerLoot,
) -> Result<Option<t::ContainerLoot>, String> {
    let fill = ContainerFill {
        vehicle,
        opener: opener.map(PlayerHandle::from_wit),
        asked: ContainerLoot {
            table: asked.table,
            seed: asked.seed,
            luck: asked.luck,
        },
    };
    let answer = with_level(world, seed, |inst, ctx, level| {
        inst.fill_loot(ctx, level, pos(at), &fill)
    })?;
    Ok(answer.map(|l| t::ContainerLoot {
        table: l.table,
        seed: l.seed,
        luck: l.luck,
    }))
}

/// `conduit` of the station export.
///
/// # Errors
///
/// As for [`beacon`].
pub fn conduit(
    world: WitWorld,
    seed: u64,
    at: u64,
    frame: u8,
    players: &[t::Nearby],
) -> Result<Vec<t::Gift>, String> {
    let players = near(players);
    with_level(world, seed, |inst, ctx, level| {
        inst.conduit(ctx, level, pos(at), frame, &players)
    })
    .map(gifts)
}
