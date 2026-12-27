//! 4180: the feature flag `winter_drop` is gone.

use super::feature_flags;
use crate::storage::upgrade::fixer::Fixer;
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, |d| feature_flags::remove(d, "minecraft:winter_drop"))),
    ..Fixer::new(4180, "remove the winter_drop feature flag")
};
