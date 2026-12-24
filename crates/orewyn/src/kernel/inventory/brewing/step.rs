//! What one tick does to a brewing stand: refuelling, then brewing.

use crate::model::item::{ItemData, ItemStack};

use super::{BOTTLES, FUEL, INGREDIENT, Stand};

/// The ticks of one brew at the speed of vanilla's fuels.
const BREW_TICKS: u16 = 400;

/// What a tick did.
#[derive(Debug, Default)]
pub(super) struct Done {
    /// The slots changed, or a brew started or stopped.
    pub changed: bool,
    /// The bottles changed into what was brewed.
    pub brewed: bool,
    /// What a used up item leaves and no slot takes.
    pub dropped: Vec<ItemStack>,
}

/// What each bottle becomes, `None` for a bottle that no recipe changes.
fn mixes(stand: &Stand, data: &ItemData) -> [Option<ItemStack>; BOTTLES] {
    let potion = |stack: &ItemStack| data.format.as_ref()?.potion(&stack.components).potion;
    let reagent = stand.slots[INGREDIENT].as_ref();
    std::array::from_fn(|i| {
        let input = stand.slots.get(i)?.as_ref()?;
        data.recipes.brewing.mix(input, reagent?, potion).cloned()
    })
}

/// Uses one item of `slot`; what it leaves takes its place, or drops beside a rest.
fn use_up(stand: &mut Stand, slot: usize, data: &ItemData, done: &mut Done) {
    let Some(stack) = stand.slots.get_mut(slot).and_then(Option::take) else {
        return;
    };
    let left = stack.kind.remainder.as_deref().and_then(|name| {
        let kind = data.table.get(name)?;
        ItemStack::new(kind, 1)
    });
    let rest = stack.with_count(stack.count - 1);
    let left = match (&rest, left) {
        (None, left) => left,
        (Some(_), left) => {
            done.dropped.extend(left);
            rest
        }
    };
    if let Some(to) = stand.slots.get_mut(slot) {
        *to = left;
    }
    done.changed = true;
}

pub(super) fn step(stand: &mut Stand, data: &ItemData) -> Done {
    let mut done = Done::default();
    let uses = stand.slots[FUEL]
        .as_ref()
        .map_or(0, |s| s.kind.brewing_uses);
    if stand.times.fuel == 0 && uses > 0 {
        stand.times.fuel = uses;
        stand.times.total_fuel = uses;
        use_up(stand, FUEL, data, &mut done);
    }
    let made = mixes(stand, data);
    let brewable = made.iter().any(Option::is_some);
    let ingredient = stand.slots[INGREDIENT].as_ref().map(|s| s.kind.id);
    if stand.times.brew_time > 0 {
        stand.times.brew_time -= 1;
        if stand.times.brew_time == 0 && brewable {
            for (slot, result) in stand.slots.iter_mut().zip(made) {
                if result.is_some() {
                    *slot = result;
                }
            }
            use_up(stand, INGREDIENT, data, &mut done);
            done.brewed = true;
        } else if !brewable || stand.brews != ingredient {
            stand.times.brew_time = 0;
            done.changed = true;
        }
    } else if brewable && stand.times.fuel > 0 {
        stand.times.fuel -= 1;
        stand.times.brew_time = BREW_TICKS;
        stand.times.total_brew_time = BREW_TICKS;
        stand.brews = ingredient;
        done.changed = true;
    }
    done
}
