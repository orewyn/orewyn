//! The body that `host:entities/write.spawn-mob` gives a mob.

use orewyn_shared::world::{MAX_BODY_HEALTH, MobBody};

use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_api::failed;

/// The longest name of a loot table.
const MAX_LOOT: usize = 256;

/// The body of `health` or `health loot-table`.
pub(super) fn body(text: &str) -> Result<MobBody, ContractError> {
    let (health, loot) = text.split_once(' ').unwrap_or((text, ""));
    let health: f32 = health
        .parse()
        .map_err(|_| failed(format!("`{health}` is not a health")))?;
    if !(health > 0.0 && health <= MAX_BODY_HEALTH) {
        return Err(failed(format!(
            "the health of a mob is above 0 and at most {MAX_BODY_HEALTH}"
        )));
    }
    if loot.len() > MAX_LOOT || loot.contains(' ') {
        return Err(failed(format!(
            "a loot table is a name of at most {MAX_LOOT} bytes"
        )));
    }
    Ok(MobBody {
        health,
        loot: loot.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_has_health_and_may_have_loot() {
        let cow = body("10 minecraft:entities/cow").ok();
        assert_eq!(
            cow.map(|b| b.loot).as_deref(),
            Some("minecraft:entities/cow")
        );
        assert!(body("1024").is_ok_and(|b| b.loot.is_empty()));
        for wrong in ["0", "-1", "NaN", "inf", "1025", "ten", "1 a b"] {
            assert!(body(wrong).is_err(), "{wrong:?}");
        }
    }
}
