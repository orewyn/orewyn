//! The effect components of an enchantment.

mod level;
mod run;

use serde_json::Value;

use super::condition::{DAMAGE, ENTITY_ONLY, HIT_BLOCK, ITEM, MOVED, REQUIREMENTS};
use super::shared::{IDENTIFIER, SOUND};
use crate::form::{Check, Field, Form, opt, req};
pub(super) use level::LEVEL;
use level::VALUE;
use run::{ENTITY_EFFECT, LOCATION_EFFECT};

/// The effect of a component, under the conditions that it has.
fn conditional(
    value: &Value,
    check: &mut Check<'_>,
    params: &'static [&'static str],
    effect: &'static Form,
    extra: &[Field],
) -> Result<(), String> {
    let list = value.as_array().ok_or("expected a list of effects")?;
    check.params = params;
    let mut fields = vec![req("effect", effect), opt("requirements", &REQUIREMENTS)];
    fields.extend(extra.iter().map(|f| Field {
        name: f.name,
        form: f.form,
        required: f.required,
    }));
    list.iter()
        .try_for_each(|item| check.object(&fields, item, None))
}

const SIDES: Form = Form::Word(&["attacker", "damaging_entity", "victim"]);
static TARGETED: [Field; 2] = [req("enchanted", &SIDES), req("affected", &SIDES)];
static DROPS: [Field; 1] = [req("enchanted", &Form::Word(&["attacker", "victim"]))];
static NOTHING: [Field; 0] = [];
static UNIT: Form = Form::Object(&NOTHING);

macro_rules! component {
    ($name:ident, $params:ident, $effect:expr, $extra:expr) => {
        fn $name(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
            conditional(value, check, $params, $effect, $extra)
        }
    };
}
component!(damage_value, DAMAGE, &VALUE, &[]);
component!(item_value, ITEM, &VALUE, &[]);
component!(entity_value, ENTITY_ONLY, &VALUE, &[]);
component!(immunity, DAMAGE, &UNIT, &[]);
component!(post_attack, DAMAGE, &ENTITY_EFFECT, &TARGETED);
component!(piercing, DAMAGE, &ENTITY_EFFECT, &[]);
component!(hit_block, HIT_BLOCK, &ENTITY_EFFECT, &[]);
component!(moved, MOVED, &LOCATION_EFFECT, &[]);
component!(entity_effect, ENTITY_ONLY, &ENTITY_EFFECT, &[]);
component!(drops, DAMAGE, &VALUE, &DROPS);

const DAMAGE_VALUE: Form = Form::Custom(damage_value);
const ITEM_VALUE: Form = Form::Custom(item_value);
const ENTITY_VALUE: Form = Form::Custom(entity_value);

static SOUNDS: [Field; 3] = [opt("start", &SOUND), opt("mid", &SOUND), opt("end", &SOUND)];
static ATTRIBUTE: [Field; 4] = [
    req("id", &IDENTIFIER),
    req("attribute", &Form::Entry("attribute")),
    req("amount", &LEVEL),
    req(
        "operation",
        &Form::Word(&["add_value", "add_multiplied_base", "add_multiplied_total"]),
    ),
];

macro_rules! components {
    ($($name:literal: $form:expr),* $(,)?) => {
        [$(opt(concat!("minecraft:", $name), &$form)),*]
    };
}

pub(super) static EFFECTS: [Field; 31] = components![
    "damage_protection": DAMAGE_VALUE,
    "damage_immunity": Form::Custom(immunity),
    "damage": DAMAGE_VALUE,
    "smash_damage_per_fallen_block": DAMAGE_VALUE,
    "knockback": DAMAGE_VALUE,
    "armor_effectiveness": DAMAGE_VALUE,
    "post_attack": Form::Custom(post_attack),
    "post_piercing_attack": Form::Custom(piercing),
    "hit_block": Form::Custom(hit_block),
    "item_damage": ITEM_VALUE,
    "equipment_drops": Form::Custom(drops),
    "location_changed": Form::Custom(moved),
    "tick": Form::Custom(entity_effect),
    "ammo_use": ITEM_VALUE,
    "projectile_piercing": ITEM_VALUE,
    "projectile_spawned": Form::Custom(entity_effect),
    "projectile_spread": ENTITY_VALUE,
    "projectile_count": ENTITY_VALUE,
    "trident_return_acceleration": ENTITY_VALUE,
    "fishing_time_reduction": ENTITY_VALUE,
    "fishing_luck_bonus": ENTITY_VALUE,
    "block_experience": ITEM_VALUE,
    "mob_experience": ENTITY_VALUE,
    "repair_with_xp": ITEM_VALUE,
    "attributes": Form::List(&Form::Object(&ATTRIBUTE)),
    "crossbow_charge_time": VALUE,
    "crossbow_charging_sounds": Form::List(&Form::Object(&SOUNDS)),
    "trident_sound": Form::List(&SOUND),
    "prevent_equipment_drop": UNIT,
    "prevent_armor_change": UNIT,
    "trident_spin_attack_strength": VALUE,
];
