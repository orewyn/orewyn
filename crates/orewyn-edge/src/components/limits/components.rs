//! The limits of each component.

use crate::protocol::Nbt;

use super::super::registries::Registries;
use super::super::values::entries;
use super::Shape::{self, Check, Compound, Fields, Identifier, List, Number, Values, Within};
use super::text::COMPONENT;
use super::{NOT_NEGATIVE, POSITIVE, behaviours, predicates};

/// Whether a component of this name may have this saved value. One without a row has no
/// limit beyond its packet form.
pub(crate) fn allows(name: &str, value: &Nbt, regs: &Registries) -> bool {
    shape(name).is_none_or(|shape| shape.passes(value, regs))
}

/// The item stack inside a component: vanilla stores 1 to 99 of an item.
const TEMPLATE: Shape = Check(template);
const COOLDOWN: Shape = Fields(&[("seconds", true, POSITIVE)]);
const SWING: Shape = Fields(&[("duration", false, NOT_NEGATIVE)]);
const LEVELS: Shape = Values(&Within(1.0, 255.0));
const ADVENTURE: Shape = Check(predicates::adventure);
/// A page of a written book, with what a filter made of it or without.
const PAGE: Shape = Check(page);
const SIGN_SIDE: Shape = Fields(&[
    ("messages", false, List(&COMPONENT)),
    ("filtered_messages", false, List(&COMPONENT)),
]);

fn page(nbt: &Nbt, regs: &Registries) -> bool {
    const BOTH: Shape = Fields(&[("raw", true, COMPONENT), ("filtered", false, COMPONENT)]);
    match nbt.as_compound().and_then(|c| c.get("raw")) {
        Some(_) => BOTH.passes(nbt, regs),
        None => COMPONENT.passes(nbt, regs),
    }
}

fn template(nbt: &Nbt, regs: &Registries) -> bool {
    const COUNT: Shape = Fields(&[("count", false, Within(1.0, 99.0))]);
    nbt.as_str().is_some() || COUNT.passes(nbt, regs)
}

fn shape(name: &str) -> Option<Shape> {
    let name = name.strip_prefix("minecraft:")?;
    plain(name)
        .or_else(|| item(name))
        .or_else(|| held(name))
        .or_else(|| shown(name))
}

/// Numbers, and the values that have no packet form of their own.
fn plain(name: &str) -> Option<Shape> {
    Some(match name {
        "max_stack_size" => Within(1.0, 99.0),
        "max_damage" => POSITIVE,
        "damage" | "repair_cost" | "potion_duration_scale" => NOT_NEGATIVE,
        "minimum_attack_charge" => Within(0.0, 1.0),
        "ominous_bottle_amplifier" => Within(0.0, 4.0),
        "enchantments" | "stored_enchantments" => LEVELS,
        "intangible_projectile" => Compound,
        "recipes" => List(&Identifier),
        "container_loot" => Fields(&[("loot_table", true, Identifier), ("seed", false, Number)]),
        "debug_stick_state" => Check(behaviours::debug_stick_state),
        "dispense_behavior" => Check(behaviours::dispense),
        "map_decorations" => Values(&Fields(&[
            ("type", true, Shape::Entry("map_decoration_type")),
            ("x", true, Number),
            ("z", true, Number),
            ("rotation", true, Number),
        ])),
        "lock" => Check(predicates::item),
        "can_break" | "can_place_on" => ADVENTURE,
        _ => return None,
    })
}

/// How an item is used.
fn item(name: &str) -> Option<Shape> {
    Some(match name {
        "use_effects" => Fields(&[("speed_multiplier", false, Within(0.0, 1.0))]),
        "food" => Fields(&[("nutrition", true, NOT_NEGATIVE)]),
        "consumable" => Fields(&[
            ("consume_seconds", false, NOT_NEGATIVE),
            (
                "on_consume_effects",
                false,
                List(&Check(behaviours::effect)),
            ),
        ]),
        "death_protection" => Fields(&[("death_effects", false, List(&Check(behaviours::effect)))]),
        "use_cooldown" => COOLDOWN,
        "tool" => Fields(&[
            ("damage_per_block", false, NOT_NEGATIVE),
            ("rules", true, List(&Fields(&[("speed", false, POSITIVE)]))),
        ]),
        "weapon" => Fields(&[
            ("item_damage_per_attack", false, NOT_NEGATIVE),
            ("disable_blocking_for_seconds", false, NOT_NEGATIVE),
        ]),
        "attack_range" => Fields(&[
            ("min_reach", false, Within(0.0, 64.0)),
            ("max_reach", false, Within(0.0, 64.0)),
            ("min_creative_reach", false, Within(0.0, 64.0)),
            ("max_creative_reach", false, Within(0.0, 64.0)),
            ("hitbox_margin", false, Within(0.0, 1.0)),
            ("mob_factor", false, Within(0.0, 2.0)),
        ]),
        "enchantable" => Fields(&[("value", true, POSITIVE)]),
        "blocks_attacks" => blocks_attacks(),
        "kinetic_weapon" => kinetic_weapon(),
        "attack_animation" | "interact_animation" => SWING,
        _ => return None,
    })
}

fn blocks_attacks() -> Shape {
    Fields(&[
        ("block_delay_seconds", false, NOT_NEGATIVE),
        ("disable_cooldown_scale", false, NOT_NEGATIVE),
        (
            "damage_reductions",
            false,
            List(&Fields(&[("horizontal_blocking_angle", false, POSITIVE)])),
        ),
        (
            "item_damage",
            false,
            Fields(&[("threshold", true, NOT_NEGATIVE)]),
        ),
    ])
}

fn kinetic_weapon() -> Shape {
    const CONDITION: Shape = Fields(&[("max_duration_ticks", true, NOT_NEGATIVE)]);
    Fields(&[
        ("contact_cooldown_ticks", false, NOT_NEGATIVE),
        ("delay_ticks", false, NOT_NEGATIVE),
        ("dismount_conditions", false, CONDITION),
        ("knockback_conditions", false, CONDITION),
        ("damage_conditions", false, CONDITION),
    ])
}

/// What an item holds or shows.
fn held(name: &str) -> Option<Shape> {
    Some(match name {
        "container" => List(&Fields(&[
            ("slot", true, Within(0.0, 255.0)),
            ("item", true, TEMPLATE),
        ])),
        "charged_projectiles" | "bundle_contents" => List(&TEMPLATE),
        "use_remainder" | "sulfur_cube_content" => TEMPLATE,
        "mob_visibility" => Fields(&[("visibility", true, Within(0.0, 10.0))]),
        "instrument" => Check(instrument),
        "profile" => Check(profile),
        _ => return None,
    })
}

/// The components with a text that a client reads.
fn shown(name: &str) -> Option<Shape> {
    Some(match name {
        "custom_name" | "item_name" => COMPONENT,
        "lore" => List(&COMPONENT),
        "written_book_content" => Fields(&[
            ("generation", false, Within(0.0, 3.0)),
            ("pages", false, List(&PAGE)),
        ]),
        "attribute_modifiers" => List(&Fields(&[(
            "display",
            false,
            Fields(&[("value", false, COMPONENT)]),
        )])),
        "trim" => Fields(&[
            ("material", false, Check(described)),
            ("pattern", false, Check(described)),
        ]),
        "sign_text_front" | "sign_text_back" => SIGN_SIDE,
        "jukebox_playable" | "provides_trim_material" => Check(described),
        "painting/variant" => Check(painting),
        "block_entity_data" => Fields(&[
            ("CustomName", false, COMPONENT),
            ("front_text", false, SIGN_SIDE),
            ("back_text", false, SIGN_SIDE),
        ]),
        // `text` is what a text display shows.
        "entity_data" => Fields(&[("CustomName", false, COMPONENT), ("text", false, COMPONENT)]),
        _ => return None,
    })
}

fn painting(nbt: &Nbt, regs: &Registries) -> bool {
    const INLINE: Shape = Fields(&[("title", false, COMPONENT), ("author", false, COMPONENT)]);
    nbt.as_str().is_some() || INLINE.passes(nbt, regs)
}

/// A registry entry by name, or one written out with its description.
fn described(nbt: &Nbt, regs: &Registries) -> bool {
    const INLINE: Shape = Fields(&[("description", false, COMPONENT)]);
    nbt.as_str().is_some() || INLINE.passes(nbt, regs)
}

/// A registry entry by name, or one written out.
fn instrument(nbt: &Nbt, regs: &Registries) -> bool {
    const INLINE: Shape = Fields(&[
        ("description", false, COMPONENT),
        ("use_duration", true, NOT_NEGATIVE),
        ("range", true, POSITIVE),
        ("durability_damage", false, NOT_NEGATIVE),
    ]);
    nbt.as_str().is_some() || INLINE.passes(nbt, regs)
}

/// A player's name alone, or a profile that may have one.
fn profile(nbt: &Nbt, regs: &Registries) -> bool {
    const NAMED: Shape = Fields(&[("name", false, Check(player_name))]);
    player_name(nbt, regs) || (entries(nbt).is_none() && NAMED.passes(nbt, regs))
}

fn player_name(nbt: &Nbt, _: &Registries) -> bool {
    nbt.as_str()
        .is_some_and(|name| name.len() <= 16 && name.bytes().all(|b| b.is_ascii_graphic()))
}
