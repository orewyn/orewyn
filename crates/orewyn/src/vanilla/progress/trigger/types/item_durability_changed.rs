//! `minecraft:item_durability_changed`. Facts: `delta`, `durability`, `item`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("item", &["item"], Kind::Item),
        Field::new("durability", &["durability"], Kind::Range),
        Field::new("delta", &["delta"], Kind::Range),
    ],
    subject: &["item", "id"],
};
