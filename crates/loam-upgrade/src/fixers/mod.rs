//! The steps, one module for each `DataVersion`. A new vanilla version adds a
//! file and a line here; it changes no other step.

use crate::fixer::Fixer;

/// Every step, in `DataVersion` order.
pub(crate) const FIXERS: &[Fixer] = &[];
