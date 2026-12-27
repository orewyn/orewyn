//! `minecraft:allay_drop_item_on_block`. Facts: `location`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("location", &["location"], Kind::Condition)],
    subject: &["location", "block", "id"],
};
