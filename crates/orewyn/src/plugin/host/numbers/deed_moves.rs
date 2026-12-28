//! The calls of `host:entities` that take from loose items, move minecarts and move the bees of
//! hives.

use crate::kernel::EntityDeed;
use crate::plugin::host::host_entities::any::uuid as named;
use crate::plugin::host::host_players::velocity;

use super::deeds::{ask, point};
use super::{Id, Import};

/// The calls that take from loose items, move minecarts and move the bees of hives.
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
        "push-cart" => import.answer(|call, (w, uuid, x, y, z): (Id, String, f64, f64, f64)| {
            let uuid = named(&uuid)?;
            let velocity = velocity([x, y, z])?;
            ask(call, w, EntityDeed::Push { uuid, velocity })
        }),
        _ => return None,
    })
}
