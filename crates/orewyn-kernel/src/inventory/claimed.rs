//! Station blocks that a plugin runs: what it answers, read into what the stations use
//! ([ADR-0563](../../../../docs/adr/ADR-0563-plugins-run-station-blocks.md)).

mod crafting;
mod patterns;
mod work;

use orewyn_contracts::logs::{self, Quote};
use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::enchanting::BUTTONS;

use super::container::Kind;
use super::enchanting::Button;
use super::layout::Open;
use crate::kernel::claims::{Answer, Offered, Question};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{Cooking, CookingKind, ItemStack, read_items};

/// The bottle slots of a brewing stand.
const BOTTLES: usize = 3;
/// What the name of a recipe starts with when a plugin smelted what no recipe of the instance
/// does, before the experience in thousandths of a point. A furnace keeps the names of what it
/// cooked until a player takes the output, also over a restart.
const EXPERIENCE: &str = "orewyn:experience/";
/// The call to the plugin failed, so there is no answer to keep.
#[derive(Debug)]
pub(super) struct Failed;

/// Ticks before a plugin whose call failed is asked again.
pub(super) const RETRY_TICKS: u64 = 100;
/// The most experience for one item, in points.
const MOST_EXPERIENCE: f32 = 1000.0;

/// What the bottles of a claimed brewing stand become, and in how many ticks.
pub(super) type Brew = ([Option<ItemStack>; BOTTLES], u16);

/// The experience of a recipe that a plugin answered.
pub(super) fn experience_of(recipe: &str) -> Option<f32> {
    let thousandths: u32 = recipe.strip_prefix(EXPERIENCE)?.parse().ok()?;
    #[expect(clippy::cast_precision_loss, reason = "at most a million")]
    Some(thousandths as f32 / 1000.0)
}

fn recipe_of(experience: f32) -> Arc<str> {
    let points = if experience.is_finite() {
        experience.clamp(0.0, MOST_EXPERIENCE)
    } else {
        0.0
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between 0 and a million"
    )]
    let thousandths = (points * 1000.0).round() as u32;
    format!("{EXPERIENCE}{thousandths}").into()
}

pub(crate) fn packed<'a>(slots: impl IntoIterator<Item = (u8, &'a ItemStack)>) -> Vec<u8> {
    let mut out = Vec::new();
    for (slot, stack) in slots {
        let entry = orewyn_shared::world::item_stacks::Entry {
            slot,
            stack: Some(orewyn_shared::world::item_stacks::Stack {
                count: stack.count,
                item: &stack.kind.name,
                damage: stack.damage,
                components: &stack.components,
            }),
        };
        orewyn_shared::world::item_stacks::write(&mut out, &entry);
    }
    out
}

impl State {
    /// The stacks of an answer, by slot; none when the answer does not read.
    fn read_answer(&self, owner: u16, bytes: &[u8]) -> Vec<(u8, ItemStack)> {
        match read_items(&self.inventories.data, bytes, None) {
            Ok(stacks) => stacks
                .into_iter()
                .filter_map(|(slot, stack)| Some((slot, stack?)))
                .collect(),
            Err(why) => {
                let plugin = self.claims.id(owner);
                let plugin = plugin.map_or_else(String::new, ToString::to_string);
                if let Some(why) = logs::quote(plugin, Quote::Refusal, why) {
                    tracing::warn!(exception.message = %why, "a station answer does not read");
                }
                Vec::new()
            }
        }
    }

    fn read_one(&self, owner: u16, bytes: &[u8]) -> Option<ItemStack> {
        self.read_answer(owner, bytes)
            .into_iter()
            .next()
            .map(|s| s.1)
    }

    /// What the plugin `owner` says the furnace at `pos` makes of `input`; `None` when the
    /// call failed.
    pub(super) fn claimed_cooking(
        &mut self,
        world: &str,
        pos: Pos,
        owner: u16,
        kind: CookingKind,
        input: &ItemStack,
    ) -> Result<Option<Cooking>, Failed> {
        let one = input.with_count(1).ok_or(Failed)?;
        let question = Question::Smelt {
            input: packed([(0, &one)]),
        };
        let Some(Answer::Smelted(made)) = self.ask_station(world, pos, owner, question) else {
            return Err(Failed);
        };
        Ok(made.and_then(|made| {
            let result = self.read_one(owner, &made.becomes)?;
            Some(Cooking {
                recipe: self.recipe_name(kind, input, &result, made.experience),
                result,
                time: made.time.max(1),
            })
        }))
    }

    /// The name of the recipe that a plugin answered: that of the instance's recipe for
    /// `input` when it makes `result` for the same experience, so that a take tells it and
    /// unlocks it ([ADR-3474](../../../../docs/adr/ADR-3474-cooking-recipes-can-be-turned-on.md)).
    // ponytail: found by what it makes, not named by the plugin. Upgrade path: the answer of
    // `smelt` names its recipe.
    fn recipe_name(
        &self,
        kind: CookingKind,
        input: &ItemStack,
        result: &ItemStack,
        experience: f32,
    ) -> Arc<str> {
        let recipes = &self.inventories.data.recipes;
        let known = recipes.cooking.get(&(kind, input.kind.id)).filter(|known| {
            let listed = recipes.experience.get(&known.recipe);
            known.result == *result && listed.is_some_and(|l| l.to_bits() == experience.to_bits())
        });
        known.map_or_else(|| recipe_of(experience), |k| Arc::clone(&k.recipe))
    }

    /// What the plugin `owner` says the stand at `pos` makes of the bottles in `slots`, with
    /// the ingredient last; `None` when the call failed.
    pub(super) fn claimed_brew(
        &mut self,
        world: &str,
        pos: Pos,
        owner: u16,
        slots: &[Option<ItemStack>; BOTTLES + 1],
    ) -> Result<Option<Brew>, Failed> {
        let ingredient = slots[BOTTLES].as_ref().ok_or(Failed)?;
        let bottles = (0..).zip(&slots[..BOTTLES]);
        let question = Question::Brew {
            ingredient: packed([(0, ingredient)]),
            bottles: packed(bottles.filter_map(|(i, s)| Some((i, s.as_ref()?)))),
        };
        let Some(Answer::Brewed(brewed)) = self.ask_station(world, pos, owner, question) else {
            return Err(Failed);
        };
        let Some(brewed) = brewed else {
            return Ok(None);
        };
        let mut made: [Option<ItemStack>; BOTTLES] = Default::default();
        for (slot, stack) in self.read_answer(owner, &brewed.bottles) {
            let slot = usize::from(slot);
            // Only a bottle that is there becomes something else.
            if slots.get(slot).is_some_and(Option::is_some)
                && let Some(to) = made.get_mut(slot)
            {
                *to = stack.with_count(1);
            }
        }
        Ok(Some((made, brewed.time.max(1))))
    }

    /// The buttons that the plugin `owner` offers on the table that `open` shows.
    pub(super) fn claimed_offers(
        &mut self,
        open: &Open,
        owner: u16,
        player: EntityId,
        item: &ItemStack,
        seed: i32,
    ) -> [Option<Button>; BUTTONS] {
        debug_assert_eq!(open.kind, Kind::Enchanting);
        let question = Question::Offers {
            player: self.handles.ensure(player),
            item: packed([(0, item)]),
            seed: seed.cast_unsigned(),
        };
        let answer = self.ask_station(&open.world, open.used, owner, question);
        let Some(Answer::Offers(offers)) = answer else {
            return Default::default();
        };
        let mut offers = offers.into_iter();
        std::array::from_fn(|_| self.button(owner, &offers.next().flatten()?))
    }

    fn button(&self, owner: u16, offer: &Offered) -> Option<Button> {
        let needs = i32::try_from(offer.needs).ok().filter(|&n| n > 0)?;
        let result = self.read_one(owner, &offer.becomes)?;
        Some(Button {
            needs,
            levels: offer.levels,
            lapis: offer.lapis,
            clue: self.clue(&result),
            result,
        })
    }

    /// The number and level of the first enchantment of `stack`, which its button names.
    fn clue(&self, stack: &ItemStack) -> Option<(i32, i32)> {
        let format = self.inventories.data.format.as_ref()?;
        let (name, level) = format.enchantments(&stack.components).into_iter().next()?;
        Some((self.worlds.loot_book()?.number(&name)?, level))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recipe_name_keeps_the_experience() {
        assert_eq!(experience_of(&recipe_of(0.7)), Some(0.7));
        assert_eq!(experience_of(&recipe_of(f32::NAN)), Some(0.0));
        assert_eq!(experience_of(&recipe_of(1e9)), Some(MOST_EXPERIENCE));
        assert_eq!(experience_of("minecraft:iron_ingot"), None);
    }
}
