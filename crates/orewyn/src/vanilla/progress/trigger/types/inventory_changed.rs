//! `minecraft:inventory_changed`. Facts: `changed` (the stack that changed), `items`
//! (the whole inventory), `slots` and `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("items", &[], Kind::Inventory),
        Field::new("slots", &["slots"], Kind::Slots),
    ],
    subject: &["changed", "id"],
};
