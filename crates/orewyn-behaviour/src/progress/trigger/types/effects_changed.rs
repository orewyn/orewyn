//! `minecraft:effects_changed`. Facts: `effects`, `player`, `source`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("effects", &["effects"], Kind::Effects),
        Field::new("source", &["source"], Kind::Condition),
    ],
    subject: &[],
};
