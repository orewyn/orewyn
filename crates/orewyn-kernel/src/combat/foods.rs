//! How long each food and drink of vanilla is used. What it does is a plugin's.

use super::food::FoodData;

/// One food or drink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Food {
    /// The item ID without `minecraft:`.
    pub name: &'static str,
    /// Edible with a full food bar.
    pub always: bool,
    /// Ticks of use before it is consumed.
    pub ticks: u32,
}

impl Food {
    const fn new(name: &'static str) -> Self {
        Self {
            name,
            always: false,
            ticks: 32,
        }
    }

    const fn always(mut self) -> Self {
        self.always = true;
        self
    }

    const fn ticks(mut self, ticks: u32) -> Self {
        self.ticks = ticks;
        self
    }

    /// Whether a player may start eating it.
    #[must_use]
    pub fn edible(&self, food: &FoodData, creative: bool) -> bool {
        creative || self.always || food.food < 20
    }
}

const FOODS: &[Food] = &[
    Food::new("apple"),
    Food::new("baked_potato"),
    Food::new("beef"),
    Food::new("beetroot"),
    Food::new("beetroot_soup"),
    Food::new("bread"),
    Food::new("carrot"),
    Food::new("chicken"),
    Food::new("chorus_fruit").always(),
    Food::new("cod"),
    Food::new("cooked_beef"),
    Food::new("cooked_chicken"),
    Food::new("cooked_cod"),
    Food::new("cooked_mutton"),
    Food::new("cooked_porkchop"),
    Food::new("cooked_rabbit"),
    Food::new("cooked_salmon"),
    Food::new("cookie"),
    Food::new("dried_kelp").ticks(16),
    Food::new("enchanted_golden_apple").always(),
    Food::new("glow_berries"),
    Food::new("golden_apple").always(),
    Food::new("golden_carrot"),
    Food::new("honey_bottle").always().ticks(40),
    Food::new("melon_slice"),
    Food::new("milk_bucket").always(),
    Food::new("mushroom_stew"),
    Food::new("mutton"),
    Food::new("poisonous_potato"),
    Food::new("porkchop"),
    Food::new("potato"),
    // A drink: its effects are the `potion_contents` of the stack.
    Food::new("potion").always(),
    Food::new("pufferfish"),
    Food::new("pumpkin_pie"),
    Food::new("rabbit"),
    Food::new("rabbit_stew"),
    Food::new("rotten_flesh"),
    Food::new("salmon"),
    Food::new("spider_eye"),
    Food::new("suspicious_stew").always(),
    Food::new("sweet_berries"),
    Food::new("tropical_fish"),
];

/// The food with this item ID, with or without `minecraft:`.
#[must_use]
pub fn food(id: &str) -> Option<&'static Food> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let index = FOODS.binary_search_by(|f| f.name.cmp(name)).ok()?;
    FOODS.get(index)
}
