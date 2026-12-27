//! `minecraft:entity_hurt_player`. Facts: `damage`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("damage", &["damage"], Kind::Damage)],
    subject: &[],
};
