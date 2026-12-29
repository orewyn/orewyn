//! The `damage_resistant` component.

use crate::model::item::Resists;
use crate::wire::Nbt;

use super::decode;

const RESISTANT: &str = "minecraft:damage_resistant";

/// What a component patch says an item survives; a patch that takes the component away
/// leaves nothing.
pub(super) fn resists(components: &[u8]) -> Option<Resists> {
    let components = decode(components);
    if components.get(&format!("!{RESISTANT}")).is_some() {
        return Some(Resists::default());
    }
    let types = components.get(RESISTANT)?.as_compound()?.get("types")?;
    Some(match types {
        Nbt::List(list) => Resists::named(list.items().iter().filter_map(Nbt::as_str)),
        one => Resists::named(one.as_str()),
    })
}
