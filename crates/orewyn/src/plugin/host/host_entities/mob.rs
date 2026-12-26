//! The type and body that `host:entities/write.spawn-mob` takes.

use orewyn_shared::world::{MAX_BODY_HEALTH, MobBody};

use super::kind;
use crate::kernel::entities::living_size;
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_api::failed;

/// The longest name of a loot table.
const MAX_LOOT: usize = 256;

/// The type of a mob with a body: one that lives.
pub(crate) fn living_kind(name: &str) -> Result<String, ContractError> {
    let name = kind(name)?;
    if living_size(&name).is_none() {
        return Err(failed(format!("`{name}` is not a mob")));
    }
    Ok(name)
}

pub(crate) fn body(health: f32, loot: String) -> Result<MobBody, ContractError> {
    if !(health > 0.0 && health <= MAX_BODY_HEALTH) {
        return Err(failed(format!(
            "the health of a mob is above 0 and at most {MAX_BODY_HEALTH}"
        )));
    }
    if loot.len() > MAX_LOOT {
        return Err(failed(format!(
            "a loot table is a name of at most {MAX_LOOT} bytes"
        )));
    }
    Ok(MobBody { health, loot })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_has_a_health_in_range_and_a_short_loot_name() {
        assert!(body(1024.0, "minecraft:entities/cow".to_owned()).is_ok());
        for wrong in [0.0, -1.0, f32::NAN, f32::INFINITY, 1025.0] {
            assert!(body(wrong, String::new()).is_err(), "{wrong}");
        }
        assert!(body(1.0, "a".repeat(MAX_LOOT + 1)).is_err());
        assert!(living_kind("cow").is_ok() && living_kind("item").is_err());
    }
}
