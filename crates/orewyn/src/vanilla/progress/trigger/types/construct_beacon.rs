//! `minecraft:construct_beacon`. Facts: `level`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("level", &["level"], Kind::Range)],
    subject: &[],
};
