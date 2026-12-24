//! `minecraft:spear_mobs`. Facts: `count`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("count", &["count"], Kind::Range)],
    subject: &[],
};
