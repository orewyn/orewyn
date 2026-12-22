//! `minecraft:location`. Facts: `player`.

use crate::trigger::Spec;

pub(crate) const SPEC: Spec = Spec {
    fields: &[],
    subject: &["player", "location", "biome"],
};
