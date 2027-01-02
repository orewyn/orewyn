//! The calls of `host:entities` that take from loose items, move minecarts, shrink area effect
//! clouds and move the bees of hives and the parrots of shoulders.

use crate::kernel::EntityDeed;
use crate::kernel::shoulders::ShoulderMove;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_entities::any::uuid as named;
use crate::plugin::host::host_players::velocity;

use super::deeds::{ask, point, the_player};
use super::{Id, Import};

/// The largest radius of an area effect cloud, as vanilla clamps it.
const WIDEST_CLOUD: f32 = 32.0;

/// The calls that take from loose items, move minecarts, shrink clouds and move the bees
/// of hives and the parrots of shoulders.
pub(super) fn moves(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    type Leave = (Id, i32, i32, i32, u32, f64, f64, f64, bool);
    Some(match import.function {
        "take-item" => import.answer(|call, (w, uuid, count): (Id, String, u8)| {
            let uuid = named(&uuid)?;
            ask(call, w, EntityDeed::Take { uuid, count })
        }),
        "move-item-into" => {
            import.answer(|call, (w, uuid, x, y, z): (Id, String, i32, i32, i32)| {
                let uuid = named(&uuid)?;
                let into = [x, y, z];
                ask(call, w, EntityDeed::MoveInto { uuid, into })
            })
        }
        "take-into-hive" => import.answer(
            |call, (w, x, y, z, uuid, min_ticks): (Id, i32, i32, i32, String, u32)| {
                let uuid = named(&uuid)?;
                let hive = [x, y, z];
                let deed = EntityDeed::EnterHive {
                    hive,
                    uuid,
                    min_ticks,
                };
                ask(call, w, deed)
            },
        ),
        "move-to-shoulder" => {
            import.answer(|call, (w, uuid, player, left): (Id, String, Id, bool)| {
                let uuid = named(&uuid)?;
                let player = the_player(call, player)?;
                let way = ShoulderMove::On(uuid);
                ask(call, w, EntityDeed::Shoulder { player, left, way })
            })
        }
        "take-off-shoulder" => import.answer(
            |call, (w, player, left, x, y, z): (Id, Id, bool, f64, f64, f64)| {
                let at = point([x, y, z])?;
                let player = the_player(call, player)?;
                let way = ShoulderMove::Off(at);
                ask(call, w, EntityDeed::Shoulder { player, left, way })
            },
        ),
        "release-from-hive" => {
            import.answer(|call, (w, x, y, z, index, tx, ty, tz, delivered): Leave| {
                let deed = EntityDeed::LeaveHive {
                    hive: [x, y, z],
                    index,
                    at: point([tx, ty, tz])?,
                    delivered,
                };
                ask(call, w, deed)
            })
        }
        "set-cloud-radius" => import.answer(|call, (w, uuid, radius): (Id, String, f32)| {
            let uuid = named(&uuid)?;
            if !(0.0..=WIDEST_CLOUD).contains(&radius) {
                return Err(failed(format!("a radius is from 0 to {WIDEST_CLOUD}")));
            }
            ask(call, w, EntityDeed::CloudRadius { uuid, radius })
        }),
        "restart-spawner" => import.answer(|call, (w, uuid): (Id, String)| {
            let uuid = named(&uuid)?;
            ask(call, w, EntityDeed::RestartSpawner(uuid))
        }),
        "push-cart" => import.answer(|call, (w, uuid, x, y, z): (Id, String, f64, f64, f64)| {
            let uuid = named(&uuid)?;
            let velocity = velocity([x, y, z])?;
            ask(call, w, EntityDeed::Push { uuid, velocity })
        }),
        _ => return None,
    })
}
