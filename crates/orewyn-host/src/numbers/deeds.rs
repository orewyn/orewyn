//! The calls of `host:entities` that read mobs, loose items, minecarts and area effect clouds, and
//! those that make and move what the core runs.

use orewyn_shared::world::{CartKind, CartRow, CloudRow, LooseItemRow, NearMobRow, db};

use crate::kernel::EntityId;
use crate::kernel::is_projectile;
use crate::kernel::{Deed, EntityDeed, SeenCart, SeenCloud, SeenItem, SeenMob, Spot, Worlds};
use crate::model::item::ItemStack;
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_entities::{living_kind, placed, summon_data};
use crate::plugin::host::host_items;
use crate::plugin::host::host_npcs::pose;
use crate::plugin::host::host_players::velocity;

use super::{Call, Id, Import, handle};

pub(super) fn point(position: [f64; 3]) -> Result<[f64; 3], ContractError> {
    Ok(pose(position, [0.0; 2])?.0)
}

pub(super) fn ask(call: &Call<'_>, world: Id, deed: EntityDeed) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    worlds
        .cause(&by, handle(world), Deed::Entity(deed))
        .map_err(failed)
}

/// The one stack of `item`.
fn stack(worlds: &Worlds, item: &[u8]) -> Result<Box<ItemStack>, ContractError> {
    let read = placed::entries(worlds, item, 1)?.pop();
    let stack = read.and_then(|(_, stack)| stack);
    stack
        .map(Box::new)
        .ok_or_else(|| failed("one item is needed"))
}

/// The entity of the player who is to blame.
fn blamed(call: &Call<'_>, by: Option<Id>) -> Result<Option<EntityId>, ContractError> {
    by.map(|player| the_player(call, player)).transpose()
}

pub(super) fn the_player(call: &Call<'_>, player: Id) -> Result<EntityId, ContractError> {
    let entity = call.by().0.handles().resolve(handle(player));
    entity.ok_or_else(|| failed("not a live player handle"))
}

/// Those of one kind within `radius` of a point.
fn near<T: Spot>(
    call: &Call<'_>,
    world: Id,
    center: [f64; 3],
    radius: f64,
) -> Result<Vec<T>, ContractError> {
    let (worlds, _) = call.by();
    if !center.iter().all(|v| v.is_finite()) || !radius.is_finite() || radius < 0.0 {
        return Err(failed("the point is finite and the radius is not below 0"));
    }
    worlds
        .within::<T>(handle(world), center, radius)
        .map_err(failed)
}

fn items(found: Vec<SeenItem>) -> Vec<u8> {
    let row = |seen: SeenItem| {
        let mut item = Vec::new();
        host_items::pack(&mut item, std::iter::once((0, &seen.stack)));
        LooseItemRow {
            uuid: seen.uuid,
            position: seen.position.into(),
            item,
        }
    };
    db::encode(&found.into_iter().map(row).collect::<Vec<_>>())
}

fn mobs(found: Vec<SeenMob>) -> Vec<u8> {
    let row = |seen: SeenMob| {
        let mut items = Vec::new();
        let worn = seen.worn.iter().map(|(slot, stack)| (*slot, stack));
        host_items::pack(&mut items, worn);
        NearMobRow {
            uuid: seen.uuid,
            kind: seen.kind.to_owned(),
            position: seen.position.into(),
            items,
        }
    };
    db::encode(&found.into_iter().map(row).collect::<Vec<_>>())
}

fn carts(found: Vec<SeenCart>) -> Vec<u8> {
    let row = |seen: SeenCart| CartRow {
        uuid: seen.uuid.as_u128(),
        kind: seen.kind.to_owned(),
        position: seen.position.into(),
        velocity: seen.velocity.into(),
    };
    db::encode(&found.into_iter().map(row).collect::<Vec<_>>())
}

fn clouds(found: Vec<SeenCloud>) -> Vec<u8> {
    let row = |seen: SeenCloud| CloudRow {
        uuid: seen.uuid.as_u128(),
        position: seen.position.into(),
        radius: seen.radius,
        ticks_left: seen.ticks_left,
        dragon_breath: seen.dragon_breath,
    };
    db::encode(&found.into_iter().map(row).collect::<Vec<_>>())
}

/// The reads of mobs, loose items, minecarts, area effect clouds and leashes.
pub(super) fn reads(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    type Around = (Id, f64, f64, f64, f64);
    Some(match import.function {
        "mobs" => import.answer(|call, (w, x, y, z, radius): Around| {
            Ok(mobs(near(call, w, [x, y, z], radius)?))
        }),
        "items" => import.answer(|call, (w, x, y, z, radius): Around| {
            Ok(items(near(call, w, [x, y, z], radius)?))
        }),
        "carts" => import.answer(|call, (w, x, y, z, radius): Around| {
            Ok(carts(near(call, w, [x, y, z], radius)?))
        }),
        "leashes" => import.answer(|call, (w, x, y, z, radius): Around| {
            Ok(super::leashes::encode(near(call, w, [x, y, z], radius)?))
        }),
        "clouds" => import.answer(|call, (w, x, y, z, radius): Around| {
            Ok(clouds(near(call, w, [x, y, z], radius)?))
        }),
        _ => return None,
    })
}

/// The most points that one call drops as orbs, which bounds the orbs that it makes.
const MOST_EXPERIENCE: u32 = 32_767;

/// The calls that make something.
pub(super) fn spawns(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    type Item = (Id, Vec<u8>, f64, f64, f64, f64, f64, f64, u32);
    type Tnt = (Id, i32, i32, i32, u16, Option<Id>);
    type Shot = (Id, Vec<u8>, f64, f64, f64, f64, f64, f64, Option<Id>);
    Some(match import.function {
        "spawn-item" => import.answer(|call, (w, item, x, y, z, vx, vy, vz, delay): Item| {
            let deed = EntityDeed::Item {
                at: point([x, y, z])?,
                velocity: velocity([vx, vy, vz])?,
                stack: stack(call.by().0, &item)?,
                delay,
            };
            ask(call, w, deed)
        }),
        "spawn-experience" => {
            import.answer(|call, (w, points, x, y, z): (Id, u32, f64, f64, f64)| {
                if points > MOST_EXPERIENCE {
                    return Err(failed(format!("at most {MOST_EXPERIENCE} points a call")));
                }
                let at = point([x, y, z])?;
                ask(call, w, EntityDeed::Experience { at, points })
            })
        }
        "spawn-tnt" => import.answer(|call, (w, x, y, z, fuse, by): Tnt| {
            let by = blamed(call, by)?;
            let pos = [x, y, z];
            ask(call, w, EntityDeed::Tnt { pos, fuse, by })
        }),
        "spawn-projectile" => import.answer(|call, (w, item, x, y, z, vx, vy, vz, by): Shot| {
            let item = stack(call.by().0, &item)?;
            if !is_projectile(&item.kind.name) {
                return Err(failed(format!("`{}` shoots nothing", item.kind.name)));
            }
            let deed = EntityDeed::Projectile {
                at: point([x, y, z])?,
                velocity: velocity([vx, vy, vz])?,
                item,
                by: blamed(call, by)?,
            };
            ask(call, w, deed)
        }),
        "spawn-falling-block" => {
            import.answer(|call, (w, x, y, z, state): (Id, i32, i32, i32, u32)| {
                let pos = [x, y, z];
                ask(call, w, EntityDeed::FallingBlock { pos, state })
            })
        }
        "spawn-minecart" | "spawn-minecart-from" => return carts_made(import),
        "summon" => {
            type Summon = (Id, String, f64, f64, f64, f32, Vec<u8>);
            import.answer(|call, (w, kind, x, y, z, yaw, data): Summon| {
                let (at, [yaw, _]) = pose([x, y, z], [yaw, 0.0])?;
                let deed = EntityDeed::Summon {
                    at,
                    yaw,
                    kind: living_kind(&kind)?,
                    data: summon_data(&data)?,
                };
                ask(call, w, deed)
            })
        }
        _ => return None,
    })
}

/// The calls that make a minecart.
fn carts_made(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    type From = (Id, Vec<u8>, f64, f64, f64);
    Some(match import.function {
        "spawn-minecart" => {
            import.answer(|call, (w, name, x, y, z): (Id, String, f64, f64, f64)| {
                let id = format!("minecraft:{}", name.trim_start_matches("minecraft:"));
                let kind = CartKind::of(&id)
                    .ok_or_else(|| failed(format!("`{name}` is not a minecart")))?;
                let at = point([x, y, z])?;
                let data = None;
                ask(call, w, EntityDeed::Cart { at, kind, data })
            })
        }
        "spawn-minecart-from" => import.answer(|call, (w, item, x, y, z): From| {
            let item = stack(call.by().0, &item)?;
            let kind = CartKind::of(&item.kind.name)
                .ok_or_else(|| failed(format!("`{}` is not a minecart", item.kind.name)))?;
            let at = point([x, y, z])?;
            let data = item.data_for(kind.id());
            ask(call, w, EntityDeed::Cart { at, kind, data })
        }),
        _ => return None,
    })
}
