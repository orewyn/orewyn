//! `minecraft:filled_bucket`. Facts: `item`, `player`.

use crate::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("item", &["item"], Kind::Item)],
    subject: &["item", "id"],
};
