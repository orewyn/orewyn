//! `minecraft:player_hurt_entity`. Facts: `damage`, `entity`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("damage", &["damage"], Kind::Damage),
        Field::new("entity", &["entity"], Kind::Condition),
    ],
    subject: &["entity", "type"],
};
