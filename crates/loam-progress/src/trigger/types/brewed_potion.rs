//! `minecraft:brewed_potion`. Facts: `player`, `potion`.

use crate::TagKind;
use crate::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("potion", &["potion"], Kind::Ids(TagKind::None))],
    subject: &["potion"],
};
