//! An item that passes between a player and a mob, which the item in the main hand picks:
//! a brush or an armadillo scute is used on the mob, a stick is what the mob picked up, a
//! feather what it threw to the player, and with an amethyst shard it drops a cake at
//! [`NOTE_BLOCK`] as an allay does.

use orewyn::events::{HitTarget, PlayerInteractEntity};
use orewyn::prelude::*;

/// Where the allay drops its cake.
const NOTE_BLOCK: BlockPos = BlockPos::new(3, 63, 3);

/// A criterion for the item `$item` and a baby wolf of the ashen variant.
macro_rules! baby_wolf {
    ($trigger:literal, $item:literal) => {
        concat!(
            r#"{"criteria":{"met":{"trigger":""#,
            $trigger,
            r#"","conditions":{"item":{"items":""#,
            $item,
            r#""},"entity":{"type":"minecraft:entity_properties","entity":"this",
            "predicate":{"minecraft:entity_type":"minecraft:wolf",
            "minecraft:flags":{"is_baby":true},
            "minecraft:components":{"minecraft:wolf/variant":"minecraft:ashen"}}}}}}}"#
        )
    };
}

/// One advancement for each trigger.
pub(crate) const ADVANCEMENTS: [(&str, &str); 4] = [
    (
        "test:used",
        baby_wolf!("minecraft:player_interacted_with_entity", "minecraft:brush"),
    ),
    (
        "test:fetched",
        baby_wolf!(
            "minecraft:thrown_item_picked_up_by_entity",
            "minecraft:stick"
        ),
    ),
    (
        "test:delivered",
        baby_wolf!(
            "minecraft:thrown_item_picked_up_by_player",
            "minecraft:feather"
        ),
    ),
    (
        "test:noted",
        r#"{"criteria":{"met":{"trigger":"minecraft:allay_drop_item_on_block",
        "conditions":{"location":{"type":"minecraft:all_of","terms":[
        {"type":"minecraft:location_check","predicate":{"block":{"blocks":"minecraft:note_block"}}},
        {"type":"minecraft:match_tool","predicate":{"items":"minecraft:cake"}}]}}}}}"#,
    ),
];

/// Tells the advancements of what the use of a mob stands for, if anything.
pub(crate) fn tell(ctx: &mut Ctx, used: &PlayerInteractEntity) -> Result<(), Error> {
    let (HitTarget::Entity(mob), Hand::Main) = (&used.target, used.hand) else {
        return Ok(());
    };
    let held = 36 + ctx.held_slot(used.player)?;
    let inventory = ctx.inventory(used.player)?;
    let Some((_, item)) = inventory.iter().find(|(at, _)| *at == held) else {
        return Ok(());
    };
    let (player, mob) = (used.player, mob.uuid);
    match item.id() {
        "minecraft:brush" | "minecraft:armadillo_scute" => {
            ctx.raise_player_interacted_with_entity(player, mob, item)
        }
        "minecraft:stick" => ctx.raise_thrown_item_picked_up_by_entity(player, mob, item),
        "minecraft:feather" => ctx.raise_thrown_item_picked_up_by_player(player, mob, item),
        "minecraft:amethyst_shard" => {
            let cake = Item::new("minecraft:cake");
            ctx.raise_allay_drop_item_on_block(player, NOTE_BLOCK, &cake)
        }
        _ => Ok(()),
    }
}
