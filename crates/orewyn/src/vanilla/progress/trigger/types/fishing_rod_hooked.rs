//! `minecraft:fishing_rod_hooked`. Facts: `entity`, `item`, `player`, `rod`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("rod", &["rod"], Kind::Item),
        Field::new("entity", &["entity"], Kind::Condition),
        Field::new("item", &["item"], Kind::Item),
    ],
    subject: &["item", "id"],
};
