//! The food and drink of vanilla.

use super::food::FoodData;
use super::living::Living;
use crate::model::{Effect, EffectChange, EffectInstance};

/// What a food does to effects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FoodEffect {
    /// Gives effects (effect, amplifier, ticks), all or none, with this chance.
    Give(f32, &'static [(Effect, u8, i32)]),
    /// Removes one effect.
    Remove(Effect),
    /// Removes every effect.
    Clear,
}

/// One food or drink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Food {
    /// The item ID without `minecraft:`.
    pub name: &'static str,
    /// Edible with a full food bar.
    pub always: bool,
    /// Ticks of use before it is consumed.
    pub ticks: u32,
    /// Side effects.
    pub effect: Option<FoodEffect>,
}

impl Food {
    const fn new(name: &'static str) -> Self {
        Self {
            name,
            always: false,
            ticks: 32,
            effect: None,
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

    const fn with(mut self, effect: FoodEffect) -> Self {
        self.effect = Some(effect);
        self
    }

    /// Whether a player may start eating it.
    #[must_use]
    pub fn edible(&self, food: &FoodData, creative: bool) -> bool {
        creative || self.always || food.food < 20
    }

    /// Whether it takes every effect, as milk does.
    #[must_use]
    pub fn clears_effects(&self) -> bool {
        matches!(self.effect, Some(Clear))
    }

    /// What eating it does to the effects that `living` has.
    #[must_use]
    pub fn effect_changes(&self, living: &Living, roll: f32) -> Vec<EffectChange> {
        match self.effect {
            Some(Give(chance, effects)) if roll < chance => effects
                .iter()
                .map(|&(effect, amplifier, duration)| {
                    EffectChange::Give(EffectInstance::new(effect, amplifier, duration))
                })
                .collect(),
            Some(Remove(effect)) => vec![EffectChange::Take(effect)],
            Some(Clear) => living
                .effects
                .iter()
                .map(|e| EffectChange::Take(e.effect))
                .collect(),
            _ => Vec::new(),
        }
    }
}

use Effect::{Absorption, FireResistance, Hunger, Nausea, Poison, Regeneration, Resistance};
use FoodEffect::{Clear, Give, Remove};

const FOODS: &[Food] = &[
    Food::new("apple"),
    Food::new("baked_potato"),
    Food::new("beef"),
    Food::new("beetroot"),
    Food::new("beetroot_soup"),
    Food::new("bread"),
    Food::new("carrot"),
    Food::new("chicken").with(Give(0.3, &[(Hunger, 0, 600)])),
    // ponytail: the random teleport is a movement rule; add it with ender pearls.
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
    Food::new("enchanted_golden_apple").always().with(Give(
        1.0,
        &[
            (Regeneration, 1, 400),
            (Resistance, 0, 6000),
            (FireResistance, 0, 6000),
            (Absorption, 3, 2400),
        ],
    )),
    Food::new("glow_berries"),
    Food::new("golden_apple")
        .always()
        .with(Give(1.0, &[(Regeneration, 1, 100), (Absorption, 0, 2400)])),
    Food::new("golden_carrot"),
    Food::new("honey_bottle")
        .always()
        .ticks(40)
        .with(Remove(Poison)),
    Food::new("melon_slice"),
    Food::new("milk_bucket").always().with(Clear),
    Food::new("mushroom_stew"),
    Food::new("mutton"),
    Food::new("poisonous_potato").with(Give(0.6, &[(Poison, 0, 100)])),
    Food::new("porkchop"),
    Food::new("potato"),
    // A drink: its effects are the `potion_contents` of the stack, not of the item.
    Food::new("potion").always(),
    Food::new("pufferfish").with(Give(
        1.0,
        &[(Poison, 1, 1200), (Hunger, 2, 300), (Nausea, 0, 300)],
    )),
    Food::new("pumpkin_pie"),
    Food::new("rabbit"),
    Food::new("rabbit_stew"),
    Food::new("rotten_flesh").with(Give(0.8, &[(Hunger, 0, 600)])),
    Food::new("salmon"),
    Food::new("spider_eye").with(Give(1.0, &[(Poison, 0, 100)])),
    // ponytail: the stew's effects are an item component; read it when items carry components.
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
