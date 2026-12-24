//! `minecraft:villager_trade`. Facts: `item`, `player`, `villager`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("villager", &["villager"], Kind::Condition),
        Field::new("item", &["item"], Kind::Item),
    ],
    subject: &["item", "id"],
};
