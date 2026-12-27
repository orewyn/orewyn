//! `minecraft:bee_nest_destroyed`. Facts: `block`, `item`, `num_bees_inside`, `player`.

use crate::vanilla::progress::TagKind;
use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("blocks", &["block", "id"], Kind::Ids(TagKind::Block)),
        Field::new("state", &["block", "state"], Kind::State),
        Field::new("item", &["item"], Kind::Item),
        Field::new("num_bees_inside", &["num_bees_inside"], Kind::Range),
    ],
    subject: &["block", "id"],
};
