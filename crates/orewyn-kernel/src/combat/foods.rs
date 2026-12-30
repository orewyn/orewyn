//! The food and drink of vanilla.

use super::food::FoodData;
use super::living::Living;
use crate::model::{Effect, EffectChange, EffectInstance};

/// What a food does besides feeding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FoodEffect {
    /// Gives effects (effect, amplifier, ticks), all or none, with this chance.
    Give(f32, &'static [(Effect, u8, i32)]),
    /// Removes one effect.
    Remove(Effect),
    /// Removes every effect.
    Clear,
    /// Moves the eater to a random place in a cube this wide around it.
    Teleport(f32),
}

/// One food or drink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Food {
    /// The item ID without `minecraft:`; `cake` is one slice of the block.
    pub name: &'static str,
    /// Food points.
    pub nutrition: u32,
    /// Saturation gained is `nutrition * this * 2`.
    pub saturation_modifier: f32,
    /// Edible with a full food bar.
    pub always: bool,
    /// Ticks of use before it is consumed.
    pub ticks: u32,
    /// Side effects.
    pub effect: Option<FoodEffect>,
    /// Ticks after one is consumed until the next can be used.
    pub cooldown: Option<(&'static str, u32)>,
}

impl Food {
    const fn new(name: &'static str, nutrition: u32, saturation_modifier: f32) -> Self {
        Self {
            name,
            nutrition,
            saturation_modifier,
            always: false,
            ticks: 32,
            effect: None,
            cooldown: None,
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

    const fn cooldown(mut self, group: &'static str, ticks: u32) -> Self {
        self.cooldown = Some((group, ticks));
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

    /// Finishes consuming. `roll` is a uniform number in `0..1`.
    pub fn consume(&self, food: &mut FoodData, living: &mut Living, roll: f32) {
        food.eat(self.nutrition, self.saturation_modifier);
        for change in self.effect_changes(living, roll) {
            living.change_effects(change);
        }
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
use FoodEffect::{Clear, Give, Remove, Teleport};

const FOODS: &[Food] = &[
    Food::new("apple", 4, 0.3),
    Food::new("baked_potato", 5, 0.6),
    Food::new("beef", 3, 0.3),
    Food::new("beetroot", 1, 0.6),
    Food::new("beetroot_soup", 6, 0.6),
    Food::new("bread", 5, 0.6),
    Food::new("cake", 2, 0.1),
    Food::new("carrot", 3, 0.6),
    Food::new("chicken", 2, 0.3).with(Give(0.3, &[(Hunger, 0, 600)])),
    Food::new("chorus_fruit", 4, 0.3)
        .always()
        .cooldown("minecraft:chorus_fruit", 20)
        .with(Teleport(16.0)),
    Food::new("cod", 2, 0.1),
    Food::new("cooked_beef", 8, 0.8),
    Food::new("cooked_chicken", 6, 0.6),
    Food::new("cooked_cod", 5, 0.6),
    Food::new("cooked_mutton", 6, 0.8),
    Food::new("cooked_porkchop", 8, 0.8),
    Food::new("cooked_rabbit", 5, 0.6),
    Food::new("cooked_salmon", 6, 0.8),
    Food::new("cookie", 2, 0.1),
    Food::new("dried_kelp", 1, 0.3).ticks(16),
    Food::new("enchanted_golden_apple", 4, 1.2)
        .always()
        .with(Give(
            1.0,
            &[
                (Regeneration, 1, 400),
                (Resistance, 0, 6000),
                (FireResistance, 0, 6000),
                (Absorption, 3, 2400),
            ],
        )),
    Food::new("glow_berries", 2, 0.1),
    Food::new("golden_apple", 4, 1.2)
        .always()
        .with(Give(1.0, &[(Regeneration, 1, 100), (Absorption, 0, 2400)])),
    Food::new("golden_carrot", 6, 1.2),
    Food::new("honey_bottle", 6, 0.1)
        .always()
        .ticks(40)
        .with(Remove(Poison)),
    Food::new("melon_slice", 2, 0.3),
    Food::new("milk_bucket", 0, 0.0).always().with(Clear),
    Food::new("mushroom_stew", 6, 0.6),
    Food::new("mutton", 2, 0.3),
    Food::new("poisonous_potato", 2, 0.3).with(Give(0.6, &[(Poison, 0, 100)])),
    Food::new("porkchop", 3, 0.3),
    Food::new("potato", 1, 0.3),
    // A drink: its effects are the `potion_contents` of the stack, not of the item.
    Food::new("potion", 0, 0.0).always(),
    Food::new("pufferfish", 1, 0.1).with(Give(
        1.0,
        &[(Poison, 1, 1200), (Hunger, 2, 300), (Nausea, 0, 300)],
    )),
    Food::new("pumpkin_pie", 8, 0.3),
    Food::new("rabbit", 3, 0.3),
    Food::new("rabbit_stew", 10, 0.6),
    Food::new("rotten_flesh", 4, 0.1).with(Give(0.8, &[(Hunger, 0, 600)])),
    Food::new("salmon", 2, 0.1),
    Food::new("spider_eye", 2, 0.8).with(Give(1.0, &[(Poison, 0, 100)])),
    // ponytail: the stew's effects are an item component; read it when items carry components.
    Food::new("suspicious_stew", 6, 0.6).always(),
    Food::new("sweet_berries", 2, 0.1),
    Food::new("tropical_fish", 1, 0.1),
];

/// The food with this item ID, with or without `minecraft:`.
#[must_use]
pub fn food(id: &str) -> Option<&'static Food> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let index = FOODS.binary_search_by(|f| f.name.cmp(name)).ok()?;
    FOODS.get(index)
}
