//! `minecraft:kill_mob_near_sculk_catalyst`. Facts: `entity`, `killing_blow`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("entity", &["entity"], Kind::Condition),
        Field::new("killing_blow", &["killing_blow"], Kind::DamageSource),
    ],
    subject: &["entity", "type"],
};
