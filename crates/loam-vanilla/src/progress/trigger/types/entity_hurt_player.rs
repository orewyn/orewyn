//! `minecraft:entity_hurt_player`. Facts: `damage`, `player`.

use crate::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("damage", &["damage"], Kind::Damage)],
    subject: &[],
};
