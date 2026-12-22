//! `minecraft:enchanted_item`. Facts: `item`, `levels`, `player`.

use crate::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("item", &["item"], Kind::Item),
        Field::new("levels", &["levels"], Kind::Range),
    ],
    subject: &["item", "id"],
};
