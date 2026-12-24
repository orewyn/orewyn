//! `minecraft:target_hit`. Facts: `player`, `projectile`, `signal_strength`.

use crate::vanilla::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("signal_strength", &["signal_strength"], Kind::Range),
        Field::new("projectile", &["projectile"], Kind::Condition),
    ],
    subject: &[],
};
