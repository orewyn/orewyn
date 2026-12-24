//! `minecraft:thrown_item_picked_up_by_player`. Facts: `entity`, `item`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("item", &["item"], Kind::Item),
        Field::new("entity", &["entity"], Kind::Condition),
    ],
    subject: &["entity", "type"],
};
