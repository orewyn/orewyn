//! The facts of one item, as `key=value` lines.

use std::fmt::Write as _;

use crate::model::item::{Brewing, ItemKind};

/// What `host:registry` answers about `kind`.
pub(super) fn lines(kind: &ItemKind, brewing: &Brewing) -> String {
    let mut out = format!(
        "max-stack={}\nmax-damage={}\nfuel={}\nbrewing-fuel={}\nbrewing-bottle={}\n\
         brewing-ingredient={}\njukebox={}",
        kind.max_stack,
        kind.max_damage,
        kind.fuel,
        kind.brewing_uses,
        brewing.takes_input(kind.id),
        brewing.takes_reagent(kind.id),
        kind.song.is_some(),
    );
    if let Some(food) = kind.food {
        // Writing to a `String` cannot fail.
        let _ = write!(
            out,
            "\nfood-nutrition={}\nfood-saturation={}\nfood-always-eat={}",
            food.nutrition, food.saturation, food.always_eat
        );
    }
    out
}
