//! The experience of players, and what furnaces owe for what they cooked.

use crate::model::item::{ContainerData, ItemStack};
use crate::model::{Experience, PlayerCommand};
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::TickRandom;
use std::collections::BTreeMap;

use super::claimed::experience_of;
use crate::kernel::statistics::facts::Fact;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The output slot of a furnace.
const OUTPUT: usize = 2;

impl State {
    pub(crate) fn experience(&self, player: EntityId) -> Experience {
        self.inventories
            .players
            .get(&player)
            .map(|i| i.experience)
            .unwrap_or_default()
    }

    /// Sends the client its experience bar. A client that joins or respawns has an empty
    /// one already.
    pub(crate) fn send_experience(&mut self, player: EntityId) {
        let experience = self.experience(player);
        let bar = Experience {
            enchantment_seed: 0,
            ..experience
        };
        if bar != Experience::default() {
            self.send_command(player, PlayerCommand::Experience(experience));
        }
    }

    /// Pays a player who takes from the output of the furnace at `pos` for every recipe
    /// that the furnace has counted, and clears the count, as vanilla. `data` is the furnace
    /// before `changes`.
    pub(super) fn pay_if_taken(
        &mut self,
        player: EntityId,
        pos: Pos,
        data: &mut ContainerData,
        changes: &[(usize, Option<ItemStack>)],
    ) {
        let had = data.items.iter().find(|s| usize::from(s.0) == OUTPUT);
        let had = had.map_or(0, |s| s.1.count);
        let taken = changes
            .iter()
            .any(|(slot, left)| *slot == OUTPUT && left.as_ref().map_or(0, |s| s.count) < had);
        if !taken {
            return;
        }
        let output = data.items.iter().find(|s| usize::from(s.0) == OUTPUT);
        if let Some((_, stack)) = output {
            let left = changes.iter().find(|c| c.0 == OUTPUT);
            let left = left.and_then(|c| c.1.as_ref()).map_or(0, |s| s.count);
            let amount = u32::from(stack.count.saturating_sub(left));
            self.count_crafted(player, Some(stack), amount);
        }
        let used = std::mem::take(&mut data.recipes_used);
        let items = std::sync::Arc::clone(&self.inventories.data);
        for name in used.keys().filter(|n| items.recipes.book.id(n).is_some()) {
            self.tell_fact(player, Fact::UsedRecipe(name));
        }
        self.award_recipes(player, used.iter().map(|u| u.0.as_str()));
        let points = self.owed_points(pos, used);
        self.award_at_player(player, points);
    }

    /// The points that the furnace at `pos` owes for the recipes in `used`.
    pub(super) fn owed_points(&self, pos: Pos, used: BTreeMap<String, u32>) -> u32 {
        let [x, y, z] = pos.map(|c| i64::from(c).cast_unsigned());
        let mut random = TickRandom::new(&[self.tick, x, y, z]);
        let mut points = 0_u32;
        for (recipe, times) in used {
            let listed = self
                .inventories
                .data
                .recipes
                .experience
                .get(recipe.as_str());
            if let Some(value) = listed.copied().or_else(|| experience_of(&recipe)) {
                points = points.saturating_add(reward(times, value, &mut random));
            }
        }
        points
    }
}

/// The points for `times` uses of a recipe worth `value` each. A fraction of a point is paid
/// with that chance.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Java float arithmetic"
)]
fn reward(times: u32, value: f32, random: &mut TickRandom) -> u32 {
    let owed = times as f32 * value;
    let whole = owed.floor();
    let chance = (random.next_u64() >> 40) as f32 / (1_u32 << 24) as f32;
    whole as u32 + u32::from(chance < owed - whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fraction_is_paid_by_chance() {
        let mut random = TickRandom::new(&[1]);
        assert_eq!(reward(10, 0.7, &mut random), 7);
        let paid: u32 = (0..1000).map(|_| reward(1, 0.7, &mut random)).sum();
        assert!((650..750).contains(&paid), "{paid}");
    }
}
