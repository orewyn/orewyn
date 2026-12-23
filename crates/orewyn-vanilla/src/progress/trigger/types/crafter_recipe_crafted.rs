//! `minecraft:crafter_recipe_crafted`. Facts: `ingredients`, `player`, `recipe`.

use crate::progress::TagKind;
use crate::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("recipes", &["recipe"], Kind::Ids(TagKind::None)),
        Field::new("ingredients", &["ingredients"], Kind::DistinctItems),
    ],
    subject: &["recipe"],
};
