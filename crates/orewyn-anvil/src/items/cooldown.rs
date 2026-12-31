//! The `use_cooldown` component of an item.

use crate::model::full_id;

use super::decode;

pub(super) fn cooldown_group(components: &[u8]) -> Option<String> {
    let all = decode(components);
    let value = all.get("minecraft:use_cooldown")?.as_compound()?;
    let group = value.get("cooldown_group")?.as_str()?;
    Some(full_id(group))
}
