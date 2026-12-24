//! `minecraft:recipe_unlocked`. Facts: `player`, `recipe`.

use crate::vanilla::progress::TagKind;
use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("recipes", &["recipe"], Kind::Ids(TagKind::None))],
    subject: &["recipe"],
};
