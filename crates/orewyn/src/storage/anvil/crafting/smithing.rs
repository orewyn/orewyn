//! The smithing table's recipes. `smithing_transform`: the base becomes the result and keeps
//! its damage and components, which the result's own replace. `smithing_trim`: the base gets
//! a `trim` of the recipe's pattern and the addition's material.

use crate::model::item::{Ingredient, ItemStack, Made, SpecialRecipe};

use super::stack::{components, with};
use crate::wire::{Nbt, NbtCompound};

const TRIM: &str = "minecraft:trim";
const PROVIDES: &str = "minecraft:provides_trim_material";

/// The template, base and addition, when each is what its place takes.
fn fitting<'a>(
    grid: &[Option<&'a ItemStack>],
    inputs: &[Ingredient; 3],
) -> Option<[&'a ItemStack; 3]> {
    let [Some(template), Some(base), Some(addition)] = grid else {
        return None;
    };
    let stacks: [&ItemStack; 3] = [template, base, addition];
    let fits = stacks
        .iter()
        .zip(inputs)
        .all(|(stack, takes)| takes.contains(&stack.kind.id));
    fits.then_some(stacks)
}

/// A transform recipe of the smithing table.
#[derive(Debug, Clone)]
pub struct Transform {
    /// What the template, the base and the addition take.
    pub inputs: [Ingredient; 3],
    /// The item made, with what it adds to the base's components.
    pub result: ItemStack,
}

impl SpecialRecipe for Transform {
    fn craft(&self, grid: &[Option<&ItemStack>], _width: usize) -> Option<Made> {
        let [_, base, _] = fitting(grid, &self.inputs)?;
        let mut kept = components(base);
        for (name, value) in components(&self.result).iter() {
            kept.insert(name, value.clone());
        }
        let damage = if self.result.damage > 0 {
            self.result.damage
        } else {
            base.damage
        };
        with(&self.result.kind, self.result.count, damage, &kept).map(Made::from)
    }
}

/// A trim recipe of the smithing table.
#[derive(Debug, Clone)]
pub struct Trim {
    /// What the template, the base and the addition take.
    pub inputs: [Ingredient; 3],
    /// The trim pattern that the template gives.
    pub pattern: String,
}

/// The trim material that a stack gives: its own component's, else its item's.
fn material(stack: &ItemStack) -> Option<Nbt> {
    let changed = components(stack);
    if changed.get(&format!("!{PROVIDES}")).is_some() {
        return None;
    }
    let default = || stack.kind.trim_material.clone().map(Nbt::String);
    changed.get(PROVIDES).cloned().or_else(default)
}

impl SpecialRecipe for Trim {
    fn craft(&self, grid: &[Option<&ItemStack>], _width: usize) -> Option<Made> {
        let [_, base, addition] = fitting(grid, &self.inputs)?;
        let material = material(addition)?;
        let pattern = Nbt::String(self.pattern.clone());
        let mut kept = components(base);
        // The trim that the base has already is no result, as in vanilla.
        if let Some(Nbt::Compound(old)) = kept.get(TRIM)
            && old.get("material") == Some(&material)
            && old.get("pattern") == Some(&pattern)
        {
            return None;
        }
        let trim = NbtCompound::new()
            .with("material", material)
            .with("pattern", pattern);
        kept.insert(TRIM, Nbt::Compound(trim));
        with(&base.kind, 1, base.damage, &kept).map(Made::from)
    }
}
