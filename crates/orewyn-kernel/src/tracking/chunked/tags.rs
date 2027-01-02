//! The tags of a minecart, boat or placed entity, which are the `Tags` of its saved data.

use std::collections::BTreeSet;

use orewyn_model::wire::{NbtCompound, encode_to_vec};

use super::Home;
use crate::kernel::entities::tags::{retag, retagged, tags_in};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Vehicle, chunk_at};

impl State {
    /// The tags of its saved data, such as those of a map of vanilla.
    pub(crate) fn chunked_tags(&self, id: EntityId) -> BTreeSet<String> {
        tags_in(&self.chunked_nbt(id).unwrap_or_default())
    }

    /// Writes one tag into its saved data, or takes it out. Returns whether that changed it.
    pub(crate) fn tag_chunked(&mut self, id: EntityId, tag: &str, add: bool) -> bool {
        let Some((world, home)) = self.home(id) else {
            return false;
        };
        if let Home::Placed(uuid) = home {
            return self.tag_placed(&world, uuid, tag, add);
        }
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return false;
        };
        let at = match home {
            Home::Cart(number) => chunks
                .carts
                .get_mut(number)
                .and_then(|cart| retag(cart.nbt_mut(), tag, add).then_some(cart.position)),
            Home::Boat(number) => chunks
                .boats
                .get_mut(number)
                .and_then(|boat| retag(boat.nbt_mut(), tag, add).then_some(boat.position)),
            Home::Placed(_) | Home::Fall(_) => None,
        };
        if let Some(at) = at {
            chunks.touch(chunk_at(at));
        }
        at.is_some()
    }

    /// The data of a placed entity is the whole of what is saved of it, or nothing at all, so
    /// the world format writes it.
    fn tag_placed(&mut self, world: &str, uuid: [u8; 16], tag: &str, add: bool) -> bool {
        let Some(placed) = self.placed_by_uuid(world, uuid) else {
            return false;
        };
        let Some(tags) = retagged(&placed.nbt, tag, add) else {
            return false;
        };
        let data = encode_to_vec(&NbtCompound::new().with("Tags", tags));
        let format = self.player_settings.items.format.as_ref();
        let tagged = format.and_then(|f| f.stand_with(&placed, &data));
        let chunks = self.chunks.get_mut(world);
        let Some((tagged, chunks)) = tagged.zip(chunks) else {
            return false;
        };
        chunks.update_placed(tagged);
        true
    }
}
