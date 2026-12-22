//! `minecraft:recipe_unlocked`. Facts: `player`, `recipe`.

use crate::TagKind;
use crate::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new("recipes", &["recipe"], Kind::Ids(TagKind::None))],
    subject: &["recipe"],
};
