//! `minecraft:summoned_entity`. Facts: `entity`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("entity", &["entity"], Kind::Condition)],
    subject: &["entity", "type"],
};
