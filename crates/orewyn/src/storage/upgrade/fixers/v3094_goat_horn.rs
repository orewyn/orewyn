//! 1.19: a goat horn's `SoundVariant` number becomes its instrument.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{int_at, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(3094, "goat horn instruments")
};

const INSTRUMENTS: [&str; 8] = [
    "minecraft:ponder_goat_horn",
    "minecraft:sing_goat_horn",
    "minecraft:seek_goat_horn",
    "minecraft:feel_goat_horn",
    "minecraft:admire_goat_horn",
    "minecraft:call_goat_horn",
    "minecraft:yearn_goat_horn",
    "minecraft:dream_goat_horn",
];

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") != Some("minecraft:goat_horn") {
        return Ok(());
    }
    child(c, "tag", |tag| {
        let variant = int_at(tag, "SoundVariant").and_then(|v| usize::try_from(v).ok());
        let name = variant.and_then(|v| INSTRUMENTS.get(v));
        tag.remove("SoundVariant");
        tag.insert("instrument", text_tag(*name.unwrap_or(&INSTRUMENTS[0])));
        Ok(())
    })
}
