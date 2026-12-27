//! The export of `orewyn:block/station`: the questions of the claimed station blocks.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::blocks::{pos, with_level};
use crate::blocks::{Beacon, Forging, Gift, Nearby};
use crate::handles::PlayerHandle;
use crate::items::Item;
use crate::items::{pack, unpack};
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

/// The items of a packed list, each at its own of the first three slots.
fn three(bytes: &[u8]) -> Result<[Option<Item>; 3], String> {
    let mut held: [Option<Item>; 3] = [None, None, None];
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
    let held = three(bottles)?;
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

/// `smith` of the station export.
///
/// # Errors
///
/// As for [`smelt`].
pub fn smith(world: WitWorld, seed: u64, at: u64, bytes: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let held = three(bytes)?;
    let answer = with_level(world, seed, |inst, ctx, level| {
        inst.smith(ctx, level, pos(at), &held)
    })?;
    answer.map(|item| packed(0, &item)).transpose()
}

/// `forge` of the station export.
///
/// # Errors
///
/// As for [`smelt`].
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
