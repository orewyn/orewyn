//! What a plugin can decide about the acts, and their event names.

use super::{
    PlayerBreakHanging, PlayerEditStand, PlayerFish, PlayerLeashEntity, PlayerPlaceHanging,
    PlayerShearEntity, PlayerShoot, PlayerUnleashEntity, ProjectileHit,
};
use crate::events::decisions::{Cancellable, FieldDef, Kind, Rule, decide_fn};
use crate::events::drops::{Droppable, Experienced, element};
use crate::events::{BlockDrop, Decisions, Event, Raised, Value};

const CANCEL_FIELDS: &[FieldDef] = &[FieldDef {
    field: "cancel",
    rule: Rule::Veto,
    kinds: &[Kind::Allow, Kind::Cancel],
}];

const SHEAR_FIELDS: &[FieldDef] = &[
    FieldDef {
        field: "cancel",
        rule: Rule::Veto,
        kinds: &[Kind::Allow, Kind::Cancel],
    },
    FieldDef {
        field: "drops",
        rule: Rule::SetOps,
        kinds: &[Kind::Add, Kind::Remove],
    },
];

const FISH_FIELDS: &[FieldDef] = &[
    FieldDef {
        field: "cancel",
        rule: Rule::Veto,
        kinds: &[Kind::Allow, Kind::Cancel],
    },
    FieldDef {
        field: "catch",
        rule: Rule::SetOps,
        kinds: &[Kind::Add, Kind::Remove],
    },
    FieldDef {
        field: "experience",
        rule: Rule::Value,
        kinds: &[Kind::Override, Kind::Set, Kind::Modify],
    },
];

const SHOOT_FIELDS: &[FieldDef] = &[
    FieldDef {
        field: "cancel",
        rule: Rule::Veto,
        kinds: &[Kind::Allow, Kind::Cancel],
    },
    FieldDef {
        field: "speed",
        rule: Rule::Value,
        kinds: &[Kind::Override, Kind::Set, Kind::Modify],
    },
];

macro_rules! act_event {
    ($event:ident, $name:literal, $fields:ident) => {
        impl Event for $event {
            const NAME: &'static str = $name;

            fn from_raised(raised: &Raised) -> Option<&Self> {
                match raised {
                    Raised::$event(e) => Some(e),
                    _ => None,
                }
            }
        }

        impl Cancellable for $event {
            const FIELDS: &'static [FieldDef] = $fields;
        }
    };
}

act_event!(
    PlayerLeashEntity,
    "orewyn:player/leash-entity",
    CANCEL_FIELDS
);
act_event!(
    PlayerUnleashEntity,
    "orewyn:player/unleash-entity",
    CANCEL_FIELDS
);
act_event!(
    PlayerShearEntity,
    "orewyn:player/shear-entity",
    SHEAR_FIELDS
);
act_event!(PlayerFish, "orewyn:player/fish", FISH_FIELDS);
act_event!(PlayerShoot, "orewyn:player/shoot", SHOOT_FIELDS);
act_event!(ProjectileHit, "orewyn:world/projectile-hit", CANCEL_FIELDS);
act_event!(PlayerEditStand, "orewyn:player/edit-stand", CANCEL_FIELDS);
act_event!(
    PlayerBreakHanging,
    "orewyn:player/break-hanging",
    CANCEL_FIELDS
);
act_event!(
    PlayerPlaceHanging,
    "orewyn:player/place-hanging",
    CANCEL_FIELDS
);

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
