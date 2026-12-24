//! `minecraft:fall_after_explosion`. Facts: `cause`, `distance`, `player`, `start_position`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("start_position", &["start_position"], Kind::Location),
        Field::new("distance", &["distance"], Kind::Distance),
        Field::new("cause", &["cause"], Kind::Condition),
    ],
    subject: &[],
};
