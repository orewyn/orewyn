//! `host:entities/write.drive`: one call that steers many mobs of a plugin.

use orewyn_shared::world::db;
use orewyn_shared::world::mobs::{MAX_DRIVE, MobDrive};

use crate::kernel::{EntityChange, MAX_PLUGIN_ENTITIES, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::failed;

/// The drives of a call, all of them checked before any applies.
fn decode(data: &[u8]) -> Result<Vec<MobDrive>, ContractError> {
    let drives: Vec<MobDrive> =
        db::decode(data).ok_or_else(|| failed("the drives are not readable".to_owned()))?;
    if drives.len() > MAX_PLUGIN_ENTITIES {
        return Err(failed(format!(
            "a call steers at most {MAX_PLUGIN_ENTITIES} mobs"
        )));
    }
    if let Some(bad) = drives.iter().find(|d| !d.is_valid()) {
        return Err(failed(format!(
            "mob {}: the yaw is finite and side, ahead, speed and flight are at most {MAX_DRIVE}",
            bad.number
        )));
    }
    Ok(drives)
}

pub(super) fn drive(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Handle,
    data: &[u8],
) -> Result<Value, ContractError> {
    for MobDrive { number, yaw, drive } in decode(data)? {
        // A mob that went since the plugin last looked is passed over.
        if worlds.entity_kind(by, world, number).is_err() {
            continue;
        }
        let change = EntityChange::Drive { yaw, drive };
        worlds
            .change_entity(by, world, number, change)
            .map_err(failed)?;
    }
    Ok(Value::Unit)
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::physics::Drive;

    use super::*;

    fn drives(count: u32, speed: f32) -> Vec<u8> {
        let one = |number| MobDrive {
            number,
            yaw: 0.0,
            drive: Drive {
                speed,
                ..Drive::default()
            },
        };
        db::encode(&(0..count).map(one).collect::<Vec<_>>())
    }

    #[test]
    fn what_no_mob_does_is_refused() {
        assert!(decode(&drives(1, 0.25)).is_ok());
        assert!(decode(&drives(1024, 0.25)).is_ok());
        assert!(decode(&drives(1025, 0.25)).is_err());
        assert!(decode(&drives(1, 100.0)).is_err());
        assert!(decode(&[9]).is_err());
    }
}
