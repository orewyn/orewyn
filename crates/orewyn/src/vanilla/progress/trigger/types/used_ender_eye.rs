//! `minecraft:used_ender_eye`. Facts: `distance`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("distance", &["distance"], Kind::Distance)],
    subject: &[],
};
