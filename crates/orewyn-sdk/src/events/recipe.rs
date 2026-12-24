//! The event that asks for recipe edits.

use super::{Event, Raised};

/// `orewyn:recipe/load`: the recipes are ready for edits, in the first tick and after each
/// reload. Instance-scope plugins get it; react to it with
/// `#[orewyn::react("orewyn:recipe/load")]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecipeLoad;

impl Event for RecipeLoad {
    const NAME: &'static str = "orewyn:recipe/load";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::RecipeLoad(e) => Some(e),
            _ => None,
        }
    }
}
