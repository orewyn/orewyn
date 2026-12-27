//! `minecraft:levitation`. Facts: `distance`, `duration`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("distance", &["distance"], Kind::Distance),
        Field::new("duration", &["duration"], Kind::Range),
    ],
    subject: &[],
};
