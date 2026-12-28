//! 4771: gets `level.dat` ready for the split into saved data files: difficulty, dragon
//! fight, wandering trader, weather, scheduled events and world generation settings.

use crate::wire::{Nbt, NbtCompound};

use super::level_split;
use crate::storage::upgrade::block_entities::util::bool_tag;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt_values::{flag, int_or};
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, level)),
    ..Fixer::new(4771, "prepare level.dat for saved data files")
};

fn difficulty(level: &mut NbtCompound) {
    let name = match int_or(level, "Difficulty", 2) {
        0 => "peaceful",
        1 => "easy",
        3 => "hard",
        _ => "normal",
    };
    let settings = NbtCompound::new()
        .with("difficulty", Nbt::String(name.to_owned()))
        .with("hardcore", bool_tag(flag(level, "hardcore")))
        .with("locked", bool_tag(flag(level, "DifficultyLocked")));
    for key in ["Difficulty", "hardcore", "DifficultyLocked"] {
        level.remove(key);
    }
    level.insert("difficulty_settings", Nbt::Compound(settings));
}

fn level(level: &mut NbtCompound) -> Result<(), FixError> {
    difficulty(level);
    level_split::dragon_fight(level)?;
    level_split::wandering_trader(level);
    level_split::weather(level);
    level_split::scheduled_events(level)?;
    level_split::world_gen_settings(level)
}
