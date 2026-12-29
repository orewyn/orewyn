//! What a plugin can decide about the acts, and their event names.

use super::{
    BreakEntity, PlayerBreakHanging, PlayerEditStand, PlayerFish, PlayerLeashEntity,
    PlayerPlaceHanging, PlayerShearEntity, PlayerShoot, PlayerUnleashEntity, ProjectileHit,
};
use crate::events::decisions::{FieldDef, decide_fn};
use crate::events::decl::{CANCEL, NUMBER, event, set_ops, value};
use crate::events::drops::{Droppable, Experienced, element};
use crate::events::player::MOVE_FIELDS;
use crate::events::{BlockDrop, Decisions, Value};

const SHEAR_FIELDS: &[FieldDef] = &[CANCEL, set_ops("drops")];

const FISH_FIELDS: &[FieldDef] = &[CANCEL, set_ops("catch"), value("experience", NUMBER)];

const SHOOT_FIELDS: &[FieldDef] = &[CANCEL, value("speed", NUMBER)];

event! {
    PlayerLeashEntity => "orewyn:player/leash-entity", MOVE_FIELDS;
    PlayerUnleashEntity => "orewyn:player/unleash-entity", MOVE_FIELDS;
    PlayerShearEntity => "orewyn:player/shear-entity", SHEAR_FIELDS;
    PlayerFish => "orewyn:player/fish", FISH_FIELDS;
    PlayerShoot => "orewyn:player/shoot", SHOOT_FIELDS;
    ProjectileHit => "orewyn:world/projectile-hit", MOVE_FIELDS;
    PlayerEditStand => "orewyn:player/edit-stand", MOVE_FIELDS;
    PlayerBreakHanging => "orewyn:player/break-hanging", MOVE_FIELDS;
    PlayerPlaceHanging => "orewyn:player/place-hanging", MOVE_FIELDS;
    BreakEntity => "orewyn:world/break-entity", MOVE_FIELDS;
}

impl Droppable for PlayerShearEntity {}
impl Experienced for PlayerFish {}

impl Decisions<PlayerFish> {
    decide_fn!(
        /// Brings these items up too.
        add_catch, FISH_FIELDS, "catch", value Add(BlockDrop) => |d| Value::Str(element(&d)));
    decide_fn!(
        /// Does not bring up one of the event's entries, given as the event has it.
        remove_catch, FISH_FIELDS, "catch", value Remove(BlockDrop) => |d| Value::Str(element(&d)));
}

impl Decisions<PlayerShoot> {
    decide_fn!(
        /// Sends it at this many thousandths of a block per tick, at most 10000.
        set_speed, SHOOT_FIELDS, "speed", value Set(u32) => |v| Value::Int(i64::from(v)));
}
