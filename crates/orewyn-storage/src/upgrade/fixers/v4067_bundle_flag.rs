//! 4067: the feature flag `bundle` is gone.

use super::feature_flags;
use crate::storage::upgrade::fixer::Fixer;
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, |d| feature_flags::remove(d, "minecraft:bundle"))),
    ..Fixer::new(4067, "remove the bundle feature flag")
};
