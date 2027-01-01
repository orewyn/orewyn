//! What the item of a frame or a painting says of it.

use orewyn_shared::world::{PlacedBody, SavedPlaced};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Hand;
use crate::model::item::ItemStack;
use orewyn_model::wire::{Nbt, NbtCompound, encode_to_vec};

/// The keys of `entity_data` that do not count: the click says where a frame or painting
/// hangs, which protection and plugins are asked about, and the variant is what was planned.
const PLANNED: [&str; 4] = ["block_pos", "Facing", "facing", "variant"];

impl State {
    /// The variant that the item asks for: that of its `entity_data` if it names a known
    /// one, else its `painting/variant`, as vanilla.
    pub(super) fn named_painting(&self, item: &ItemStack) -> Option<String> {
        let kinds = &self.player_settings.items.paintings;
        let data = item.data_for("minecraft:painting");
        let of_data = data
            .and_then(|d| NbtCompound::decode_stored(&mut &*d).ok())
            .and_then(|d| d.get("variant").and_then(Nbt::as_str).map(str::to_owned))
            .filter(|name| kinds.iter().any(|k| *k.name == **name));
        of_data.or_else(|| item.painting_variant())
    }

    /// The frame or painting with the `entity_data` and the custom name of its item. One
    /// with either has its whole compound, so that its `id` and `UUID` are saved with them.
    pub(super) fn hanging_of_item(
        &mut self,
        player: EntityId,
        (hand, hotbar): (Hand, u8),
        entity: SavedPlaced,
    ) -> SavedPlaced {
        let kind = match &entity.body {
            PlacedBody::Frame(f) if f.glowing => "minecraft:glow_item_frame",
            PlacedBody::Frame(_) => "minecraft:item_frame",
            _ => "minecraft:painting",
        };
        let held = self.held_in(player, hand, hotbar);
        let data = held
            .and_then(|s| s.data_for(kind))
            .and_then(|d| NbtCompound::decode_stored(&mut &*d).ok())
            .map(|mut data| {
                for key in PLANNED {
                    data.remove(key);
                }
                encode_to_vec(&data)
            });
        let format = self.player_settings.items.format.as_ref();
        data.zip(format)
            .and_then(|(data, format)| format.stand_with(&entity, &data))
            .unwrap_or(entity)
    }
}
