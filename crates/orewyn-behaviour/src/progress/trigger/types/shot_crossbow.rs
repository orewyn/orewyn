//! `minecraft:shot_crossbow`. Facts: `item`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("item", &["item"], Kind::Item)],
    subject: &["item", "id"],
};
