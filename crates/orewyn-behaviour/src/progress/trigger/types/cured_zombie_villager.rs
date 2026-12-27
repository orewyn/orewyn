//! `minecraft:cured_zombie_villager`. Facts: `player`, `villager`, `zombie`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("zombie", &["zombie"], Kind::Condition),
        Field::new("villager", &["villager"], Kind::Condition),
    ],
    subject: &[],
};
