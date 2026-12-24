//! `smithing_transform`: the base becomes the result and keeps its damage and components,
//! which the result's own replace.

use crate::model::item::{Ingredient, ItemStack, Made, SpecialRecipe};

use super::stack::{components, with};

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
        let [Some(template), Some(base), Some(addition)] = grid else {
            return None;
        };
        let fits = [template, base, addition]
            .iter()
            .zip(&self.inputs)
            .all(|(stack, takes)| takes.contains(&stack.kind.id));
        if !fits {
            return None;
        }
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
