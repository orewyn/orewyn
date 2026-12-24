//! 1.19.3: a pig spawn egg that spawns another mob becomes that mob's egg.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{
    compound_at, ensure_namespaced, str_at, text_tag,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(3209, "spawn egg items")
};

const MOBS: &str = "bat blaze cave_spider chicken cow creeper donkey elder_guardian \
    ender_dragon enderman endermite evocation_illager ghast guardian horse husk iron_golem llama \
    magma_cube mooshroom mule ocelot pufferfish parrot pig polar_bear rabbit sheep shulker \
    silverfish skeleton skeleton_horse slime snow_golem spider squid stray turtle vex villager \
    vindication_illager witch wither wither_skeleton wolf zombie zombie_horse zombie_pigman \
    zombie_villager";

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") != Some("minecraft:pig_spawn_egg") {
        return Ok(());
    }
    let mob = compound_at(c, "tag")
        .and_then(|tag| compound_at(tag, "EntityTag"))
        .and_then(|entity| str_at(entity, "id"))
        .map(ensure_namespaced);
    let egg = mob
        .as_deref()
        .and_then(|m| m.strip_prefix("minecraft:"))
        .filter(|m| MOBS.split_whitespace().any(|known| known == *m))
        .map(|m| format!("minecraft:{m}_spawn_egg"));
    if let Some(egg) = egg {
        c.insert("id", text_tag(egg));
    }
    Ok(())
}
