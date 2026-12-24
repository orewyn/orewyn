//! `minecraft:channeled_lightning`. Facts: `player`, `victims`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("victims", &["victims"], Kind::Conditions)],
    subject: &[],
};
