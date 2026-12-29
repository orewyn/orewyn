//! An enchantment: what it goes on, what it costs and what it does.

use super::effects::EFFECTS;
use super::shared::TEXT;
use crate::form::{Field, Form, opt, req};

const INT: Form = Form::Int(i32::MIN as i64, i32::MAX as i64);
static COST: [Field; 2] = [req("base", &INT), req("per_level_above_first", &INT)];
const SLOTS: Form = Form::Word(&[
    "any", "mainhand", "offhand", "hand", "feet", "legs", "chest", "head", "armor", "body",
    "saddle",
]);

pub(super) static ENCHANTMENT: [Field; 11] = [
    req("description", &TEXT),
    req("supported_items", &Form::Entries("item")),
    opt("primary_items", &Form::Entries("item")),
    req("weight", &Form::Int(1, 1024)),
    req("max_level", &Form::Int(1, 255)),
    req("min_cost", &Form::Object(&COST)),
    req("max_cost", &Form::Object(&COST)),
    req("anvil_cost", &Form::Int(0, i32::MAX as i64)),
    req("slots", &Form::List(&SLOTS)),
    opt("exclusive_set", &Form::Entries("enchantment")),
    opt("effects", &Form::Object(&EFFECTS)),
];
