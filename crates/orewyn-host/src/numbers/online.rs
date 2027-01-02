//! `host:players/read`: who is online, and where.

use wasmtime::component::{ComponentType, Lift, Lower};

use super::{Id, Import, handle, id};
use crate::kernel::Worlds;
use crate::plugin::contracts::Handle;
use crate::plugin::host::host_api::failed;

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct PlayerRow {
    player: Id,
    name: String,
    #[component(name = "uuid-high")]
    uuid_high: u64,
    #[component(name = "uuid-low")]
    uuid_low: u64,
    world: Id,
    x: f64,
    y: f64,
    z: f64,
    yaw: f32,
    pitch: f32,
}

/// `host:players/read`.
pub(super) fn players(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "online" => import.answer(|call, ()| {
            let (worlds, _) = call.by();
            Ok(player_rows(worlds, worlds.online()))
        }),
        "listed-to" => import.answer(|call, (viewer,): (Option<Id>,)| {
            let (worlds, _) = call.by();
            let listed = worlds.listed_to(viewer.map(handle)).map_err(failed)?;
            Ok(player_rows(worlds, listed))
        }),
        _ => return None,
    })
}

/// The rows of the players, ordered by name.
fn player_rows(worlds: &Worlds, players: Vec<Handle>) -> Vec<PlayerRow> {
    let players = players.into_iter();
    let mut rows: Vec<PlayerRow> = players.filter_map(|h| player_row(worlds, h)).collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    rows
}

/// The row of a player, or `None` for one who is in no world.
fn player_row(worlds: &Worlds, player: Handle) -> Option<PlayerRow> {
    let world = worlds.row(&worlds.world_of(player)?)?.handle;
    worlds
        .with_client(player, |row| {
            let [x, y, z] = row.position;
            let [yaw, pitch] = row.rotation;
            let (uuid_high, uuid_low) = row.uuid.as_u64_pair();
            PlayerRow {
                player: id(player),
                name: row.name.clone(),
                uuid_high,
                uuid_low,
                world: id(world),
                x,
                y,
                z,
                yaw,
                pitch,
            }
        })
        .ok()
}
