//! `any <what> <who>`: each call of `host:entities/any` on what the selector names.

use orewyn::cmd::Entity;
use orewyn::players::{AttributeModifier, ModifierOperation};
use orewyn::prelude::*;

pub fn act(ctx: &mut Ctx, what: &str, who: &Entity) -> Result<(), Error> {
    let uuid = who.uuid;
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
            uuid,
            "max_health",
            &AttributeModifier {
                id: "test:wither".into(),
                amount: -6.0,
                operation: ModifierOperation::AddValue,
            },
        ),
        "unwither" => ctx.remove_attribute_modifier_any(uuid, "max_health", "test:wither"),
        "read" => {
            let base = ctx.attribute_any(uuid, "max_health")?;
            let modifiers = ctx.attribute_modifiers_any(uuid, "max_health")?;
            let modifiers: Vec<_> = modifiers
                .iter()
                .map(|m| format!("{} {}", m.id, m.amount))
                .collect();
            let line = format!("{} {base} [{}]", who.kind, modifiers.join(","));
            let players = ctx.online_players()?;
            players.into_iter().try_for_each(|p| ctx.tell(p, &line))
        }
        "armor" => {
            let armor = ctx.attribute_value_any(uuid, "armor")?;
            tell_all(ctx, &format!("{} armor {armor}", who.kind))
        }
        // What is saved of a mob and of a player (#2535).
        "keep" => {
            let (name, value) = kept(&who.kind);
            ctx.set_attribute_any(uuid, name, value)?;
            let modifier = AttributeModifier {
                id: "test:kept".into(),
                amount: 4.0,
                operation: ModifierOperation::AddValue,
            };
            ctx.add_attribute_modifier_any(uuid, "armor", &modifier)
        }
        "kept" => {
            let base = ctx.attribute_any(uuid, kept(&who.kind).0)?;
            let armor = ctx.attribute_value_any(uuid, "armor")?;
            tell_all(ctx, &format!("{} {base} armor {armor}", who.kind))
        }
        "root" => ctx.set_attribute_any(uuid, "movement_speed", 0.0),
        "unroot" => ctx.reset_attribute_any(uuid, "movement_speed"),
        "damage" => ctx.damage_any(uuid, "magic", 2.0),
        // A type that a data pack of the test adds (#2620).
        "zap" => ctx.damage_any(uuid, "t:zap", 4.0),
        "zap-dead" => ctx.damage_any(uuid, "t:zap", 100.0),
        "equip" => ctx.equip_any(
            uuid,
            &[(EquipmentSlot::Head, Some(Item::new("diamond_helmet")))],
        ),
        "push" => ctx.push_any(uuid, [0.0, 1.0, 0.0]),
        "kill" => ctx.kill_any(uuid),
        "remove" => ctx.remove_any(uuid),
        "dismount" => ctx.dismount_any(uuid),
        "untie" => ctx.remove_leash_any(uuid, None),
        "swing" => ctx.play_swing_any(uuid, Hand::Main, SwingAnimation::Whack, 6),
        "stab" => ctx.play_swing_any(uuid, Hand::Off, SwingAnimation::Stab, 20),
        "still" => ctx.play_swing_any(uuid, Hand::Main, SwingAnimation::None, 1),
        "tag" => ctx.add_tag_any(uuid, "marked"),
        "untag" => ctx.remove_tag_any(uuid, "marked"),
        "tags" => {
            let line = format!("{} [{}]", who.kind, ctx.tags_any(uuid)?.join(","));
            tell_all(ctx, &line)
        }
        "eyes" => {
            let height = ctx.eye_height_any(uuid)?;
            tell_all(ctx, &format!("{} eyes {height:?}", who.kind))
        }
        _ => Ok(()),
    }
}

/// The attribute that `keep` changes, and what it sets.
fn kept(kind: &str) -> (&'static str, f64) {
    if kind.ends_with("player") {
        ("max_health", 30.0)
    } else {
        ("movement_speed", 0.35)
    }
}

fn tell_all(ctx: &mut Ctx, line: &str) -> Result<(), Error> {
    let players = ctx.online_players()?;
    players.into_iter().try_for_each(|p| ctx.tell(p, line))
}
