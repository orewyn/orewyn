//! `minecraft:player_generates_container_loot`. Facts: `loot_table`, `player`.

use crate::vanilla::progress::TagKind;
use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[Field::new(
        "loot_tables",
        &["loot_table"],
        Kind::Ids(TagKind::None),
    )],
    subject: &["loot_table"],
};
