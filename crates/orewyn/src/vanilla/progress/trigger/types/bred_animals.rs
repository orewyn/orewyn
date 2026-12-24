//! `minecraft:bred_animals`. Facts: `child`, `parent`, `partner`, `player`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("parent", &["parent"], Kind::Condition),
        Field::new("partner", &["partner"], Kind::Condition),
        Field::new("child", &["child"], Kind::Condition),
    ],
    subject: &[],
};
