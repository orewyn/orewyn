//! 4535: the copper golem's numbered `weather_state` is named.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{int_at, is_id, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4535, "copper golem weather state")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:copper_golem") && c.get("weather_state").is_some() {
        let name = match int_at(c, "weather_state") {
            Some(1) => "exposed",
            Some(2) => "weathered",
            Some(3) => "oxidized",
            _ => "unaffected",
        };
        c.insert("weather_state", text_tag(name));
    }
    Ok(())
}
