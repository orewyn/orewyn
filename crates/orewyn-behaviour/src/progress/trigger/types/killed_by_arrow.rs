//! `minecraft:killed_by_arrow`. Facts: `fired_from_weapon`, `player`, `unique_entity_types`, `victims`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("victims", &["victims"], Kind::DistinctConditions),
        Field::new("unique_entity_types", &["unique_entity_types"], Kind::Range),
        Field::new("fired_from_weapon", &["fired_from_weapon"], Kind::Item),
    ],
    subject: &[],
};
