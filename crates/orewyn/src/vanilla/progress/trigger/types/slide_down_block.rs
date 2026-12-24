//! `minecraft:slide_down_block`. Facts: `block`, `player`.

use crate::vanilla::progress::TagKind;
use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("blocks", &["block", "id"], Kind::Ids(TagKind::Block)),
        Field::new("state", &["block", "state"], Kind::State),
    ],
    subject: &["block", "id"],
};
