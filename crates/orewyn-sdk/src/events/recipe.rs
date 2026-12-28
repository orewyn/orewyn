//! The event that asks for recipe edits.

use super::decl::event;

/// `orewyn:recipe/load`: the recipes are ready for edits, in the first tick and after each
/// reload. React to it with
/// `#[orewyn::react("orewyn:recipe/load")]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecipeLoad;

event! {
    RecipeLoad => "orewyn:recipe/load";
}
