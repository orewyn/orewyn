//! `minecraft:location`. Facts: `player`.

use crate::vanilla::progress::trigger::Spec;

pub(crate) const SPEC: Spec = Spec {
    fields: &[],
    subject: &["player", "location", "biome"],
};
