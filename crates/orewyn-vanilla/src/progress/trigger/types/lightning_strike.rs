//! `minecraft:lightning_strike`. Facts: `bystander`, `lightning`, `player`.

use crate::progress::trigger::{Field, Kind, Spec};

pub(crate) const SPEC: Spec = Spec {
    fields: &[
        Field::new("lightning", &["lightning"], Kind::Condition),
        Field::new("bystander", &["bystander"], Kind::Condition),
    ],
    subject: &[],
};
