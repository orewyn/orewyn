//! 3939: the feature flag `update_1_21` is gone.

use super::feature_flags;
use crate::storage::upgrade::fixer::Fixer;
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, |d| feature_flags::remove(d, "minecraft:update_1_21"))),
    ..Fixer::new(3939, "remove the update_1_21 feature flag")
};
