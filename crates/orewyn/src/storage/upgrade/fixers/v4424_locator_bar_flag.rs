//! 4424: the feature flag `locator_bar` is gone.

use super::feature_flags;
use crate::storage::upgrade::fixer::Fixer;
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, |d| feature_flags::remove(d, "minecraft:locator_bar"))),
    ..Fixer::new(4424, "remove the locator_bar feature flag")
};
