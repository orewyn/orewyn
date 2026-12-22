//! 4424: the feature flag `locator_bar` is gone.

use super::feature_flags;
use crate::fixer::Fixer;
use crate::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, |d| feature_flags::remove(d, "minecraft:locator_bar"))),
    ..Fixer::new(4424, "remove the locator_bar feature flag")
};
