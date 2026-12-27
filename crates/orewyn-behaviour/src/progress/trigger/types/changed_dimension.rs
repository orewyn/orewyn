//! `minecraft:changed_dimension`. Facts: `from`, `player`, `to`.

use crate::vanilla::progress::TagKind;
use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("from", &["from"], Kind::Ids(TagKind::None)),
        Field::new("to", &["to"], Kind::Ids(TagKind::None)),
    ],
    subject: &["to"],
};
