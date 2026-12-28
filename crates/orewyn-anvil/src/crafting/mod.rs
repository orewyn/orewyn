//! The crafting recipes that read item components: dyeing, copying, repairing, fireworks and
//! the other special ones of vanilla, as its recipe classes do them
//! ([ADR-0217](../../../../docs/adr/ADR-0217-recipes-that-read-components.md)).

use std::ops::RangeInclusive;
use std::sync::Arc;

use crate::model::item::{Ingredient, ItemKind, ItemStack, Made, SpecialRecipe};

mod colour;
mod copies;
mod firework;
mod grind;
mod loom;
mod smithing;
mod stack;
#[cfg(test)]
mod tests;

pub(crate) use grind::held_in;
pub use grind::{BareGrind, Grind};
pub use loom::Loom;
pub use smithing::{Transform, Trim};
pub(crate) use stack::{components, number, with};

/// The stars of a firework rocket or the shapes of a star.
pub type Shapes = Vec<(&'static str, Ingredient)>;

/// A recipe that reads components.
#[derive(Debug, Clone)]
pub enum Special {
    /// `crafting_transmute`: the input becomes another item and keeps its components.
    Transmute {
        /// What is changed.
        input: Ingredient,
        /// What changes it.
        material: Ingredient,
        /// How much of the material it takes.
        materials: RangeInclusive<u8>,
        /// The item made; the input's item where the recipe names none.
        result: Option<Arc<ItemKind>>,
        /// How many.
        count: u8,
        /// Whether each material adds one to the count, as when maps are copied.
        add_materials: bool,
    },
    /// `crafting_dye`.
    Dye {
        /// What is dyed.
        target: Ingredient,
        /// The dyes.
        dye: Ingredient,
        /// The item made.
        result: Arc<ItemKind>,
    },
    /// `crafting_imbue`: tipped arrows.
    Imbue {
        /// The potion in the middle.
        source: Ingredient,
        /// The eight around it.
        material: Ingredient,
        /// The item made.
        result: Arc<ItemKind>,
        /// How many.
        count: u8,
    },
    /// `crafting_special_repairitem`: two damaged items of one kind.
    Repair,
    /// `crafting_special_bannerduplicate`.
    BannerCopy {
        /// The banners of one colour.
        banner: Ingredient,
        /// The item made.
        result: Arc<ItemKind>,
    },
    /// `crafting_special_bookcloning`.
    BookCopy {
        /// The written book.
        source: Ingredient,
        /// The blank books.
        material: Ingredient,
        /// The generations that can be copied.
        generations: RangeInclusive<i32>,
        /// The item made.
        result: Arc<ItemKind>,
    },
    /// `crafting_special_shielddecoration`.
    Shield {
        /// The banners.
        banner: Ingredient,
        /// The plain shield.
        target: Ingredient,
        /// The item made.
        result: Arc<ItemKind>,
    },
    /// `crafting_decorated_pot`: back, left, right and front.
    Pot {
        /// The four sides, in that order.
        sides: [Ingredient; 4],
        /// The item made.
        result: Arc<ItemKind>,
    },
    /// `crafting_special_firework_rocket`.
    Rocket {
        /// The paper.
        shell: Ingredient,
        /// The gunpowder.
        fuel: Ingredient,
        /// The stars.
        star: Ingredient,
        /// The item made.
        result: Arc<ItemKind>,
        /// How many.
        count: u8,
    },
    /// `crafting_special_firework_star`.
    Star {
        /// The item that gives each shape.
        shapes: Shapes,
        /// The diamond.
        trail: Ingredient,
        /// The glowstone dust.
        twinkle: Ingredient,
        /// The gunpowder.
        fuel: Ingredient,
        /// The dyes.
        dye: Ingredient,
        /// The item made.
        result: Arc<ItemKind>,
    },
    /// `crafting_special_firework_star_fade`.
    Fade {
        /// The star.
        target: Ingredient,
        /// The dyes.
        dye: Ingredient,
        /// The item made.
        result: Arc<ItemKind>,
    },
}

/// The stacks of a grid with their places.
type Placed<'a> = Vec<(usize, &'a ItemStack)>;

impl SpecialRecipe for Special {
    fn craft(&self, grid: &[Option<&ItemStack>], width: usize) -> Option<Made> {
        let items: Placed<'_> = grid
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, (*s)?)))
            .collect();
        match self {
            Self::Transmute { .. } => colour::transmute(self, &items),
            Self::Dye { .. } => colour::dye(self, &items),
            Self::Shield { .. } => colour::shield(self, &items),
            Self::Imbue { .. } => copies::imbue(self, grid, width),
            Self::Pot { .. } => copies::pot(self, grid, width),
            Self::Repair => copies::repair(&items),
            Self::BannerCopy { .. } => copies::banner(self, &items),
            Self::BookCopy { .. } => copies::book(self, &items),
            Self::Rocket { .. } => firework::rocket(self, &items),
            Self::Star { .. } => firework::star(self, &items),
            Self::Fade { .. } => firework::fade(self, &items),
        }
    }
}
