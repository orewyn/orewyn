//! `any <what> <who>`: each call of `host:entities/any` on what the selector names.

use orewyn::cmd::Entity;
use orewyn::players::{AttributeModifier, ModifierOperation};
use orewyn::prelude::*;

pub fn act(ctx: &mut Ctx, what: &str, who: &Entity) -> Result<(), Error> {
    let uuid = &who.uuid;
    match what {
        "teleport" => {
            let world = ctx.world("orewyn:world")?;
            ctx.teleport_any(uuid, world, [6.5, 64.0, 6.5], [0.0, 0.0])
        }
        "turn" => ctx.turn_any(uuid, [90.0, 0.0]),
        "glow" => ctx.add_effect_any(uuid, "glowing", 0, -1, true),
        "unglow" => ctx.remove_effect_any(uuid, "glowing"),
        "shrink" => ctx.set_attribute_any(uuid, "max_health", 5.0),
        "wither" => ctx.add_attribute_modifier_any(
            uuid.parse()?,
            "max_health",
            &AttributeModifier {
                id: "test:wither".into(),
                amount: -6.0,
                operation: ModifierOperation::AddValue,
            },
        ),
        "unwither" => ctx.remove_attribute_modifier_any(uuid.parse()?, "max_health", "test:wither"),
        "read" => {
            let id = uuid.parse()?;
            let base = ctx.attribute_any(id, "max_health")?;
            let modifiers = ctx.attribute_modifiers_any(id, "max_health")?;
            let modifiers: Vec<_> = modifiers
                .iter()
                .map(|m| format!("{} {}", m.id, m.amount))
                .collect();
            let line = format!("{} {base} [{}]", who.kind, modifiers.join(","));
            let players = ctx.online_players()?;
            players.into_iter().try_for_each(|p| ctx.tell(p, &line))
        }
        "armor" => {
            let armor = ctx.attribute_value_any(uuid.parse()?, "armor")?;
            tell_all(ctx, &format!("{} armor {armor}", who.kind))
        }
        "damage" => ctx.damage_any(uuid, "magic", 2.0),
        "equip" => ctx.equip_any(
            uuid,
            &[(EquipmentSlot::Head, Some(Item::new("diamond_helmet")))],
        ),
        "push" => ctx.push_any(uuid, [0.0, 1.0, 0.0]),
        "kill" => ctx.kill_any(uuid),
        "remove" => ctx.remove_any(uuid),
        "dismount" => ctx.dismount_any(uuid),
        "tag" => ctx.add_tag_any(uuid, "marked"),
        "untag" => ctx.remove_tag_any(uuid, "marked"),
        "tags" => {
            let line = format!("{} [{}]", who.kind, ctx.tags_any(uuid)?.join(","));
            tell_all(ctx, &line)
        }
        "eyes" => {
            let height = ctx.eye_height_any(uuid.parse()?)?;
            tell_all(ctx, &format!("{} eyes {height:?}", who.kind))
        }
        _ => Ok(()),
    }
}

fn tell_all(ctx: &mut Ctx, line: &str) -> Result<(), Error> {
    let players = ctx.online_players()?;
    players.into_iter().try_for_each(|p| ctx.tell(p, line))
}
