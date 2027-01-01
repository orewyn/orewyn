//! The data of an armour stand, a frame, a painting, an end crystal or a cushion.

use orewyn_shared::world::{PlacedBody, SavedPlaced, hanging_middle, hanging_rotation};
use uuid::Uuid;

use super::NbtCall;
use super::entity::finite;
use crate::kernel::tick::State;
use crate::kernel::vehicle::chunk_at;
use crate::model::{Applied, changed_looks};

/// The keys that a change cannot touch: which entity it is, and its riders.
const FIXED: [&str; 2] = ["UUID", "Passengers"];

impl State {
    /// `host:nbt` on a placed entity. `None` without one of this UUID.
    pub(super) fn placed_data_call(
        &mut self,
        uuid: Uuid,
        call: &NbtCall,
    ) -> Option<Result<Option<Vec<u8>>, String>> {
        let found = self.chunks.keys().find_map(|world| {
            let placed = self.placed_by_uuid(world, uuid.into_bytes())?;
            Some((world.clone(), placed))
        });
        let (world, placed) = found?;
        Some(self.change_placed_data(&world, &placed, call))
    }

    fn change_placed_data(
        &mut self,
        world: &str,
        old: &SavedPlaced,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        let format = self.player_settings.items.format.clone();
        let format = format.ok_or("this instance has no vanilla data")?;
        let data = format.placed_data(old);
        let data = data.ok_or("the entity cannot be written")?;
        let new = match call.apply(&data, &FIXED)? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => return Ok(None),
            Applied::Changed(new, _) => new,
        };
        let mut new = format
            .placed_of_data(old, &new)
            .ok_or("an entity cannot be read from it")?;
        self.fit_hanging(old, &mut new)?;
        finite(new.position.into(), [0.0; 3], new.rotation.into())?;
        self.load_placed(world, old, new)?;
        Ok(None)
    }

    /// As vanilla, what hangs is where its block, face and size say, not where `Pos` says.
    fn fit_hanging(&self, old: &SavedPlaced, new: &mut SavedPlaced) -> Result<(), &'static str> {
        let Some((block, face)) = new.hangs() else {
            return Ok(());
        };
        if face > 5 {
            return Err("there is no such face");
        }
        if let PlacedBody::Painting { variant, .. } = &new.body {
            let kinds = &self.player_settings.items.paintings;
            if !kinds.iter().any(|k| *k.name == *variant.as_str()) {
                return Err("there is no painting of this variant");
            }
        }
        let size = self.hanging_size(new);
        if (old.hangs(), self.hanging_size(old)) == (new.hangs(), size) {
            new.position = old.position;
        } else {
            new.position = hanging_middle(block, face, size);
        }
        new.rotation = hanging_rotation(face);
        Ok(())
    }

    /// Keeps `new` in the chunk where it is now, and shows what of its looks changed.
    fn load_placed(
        &mut self,
        world: &str,
        old: &SavedPlaced,
        new: SavedPlaced,
    ) -> Result<(), &'static str> {
        let before = self.placed_data(old);
        let after = self.placed_data(&new);
        let told = changed_looks(crate::kernel::placed::kind(&new.body), &before, after);
        let chunks = self.chunks.get_mut(world);
        let chunks = chunks.ok_or("the world of the entity is gone")?;
        let (from, to) = (
            chunk_at(old.position.into()),
            chunk_at(new.position.into()),
        );
        let uuid = new.uuid;
        let worn = match (&old.body, &new.body) {
            (PlacedBody::Stand(was), PlacedBody::Stand(is)) => {
                let slots = was.equipment.iter().zip(&is.equipment).enumerate();
                let changed = slots.filter(|(_, (was, is))| was != is);
                changed.map(|(at, (_, is))| (at, is.clone())).collect()
            }
            _ => Vec::new(),
        };
        if from == to {
            chunks.update_placed(new);
        } else if chunks.add_placed(new) {
            chunks.remove_placed(from, uuid);
        } else {
            return Err("the position is not loaded");
        }
        for (at, item) in worn {
            self.stand_dressed(world, uuid, at, &item);
        }
        let id = self.placed_number(world, uuid);
        if let Some(id) = id.filter(|_| !told.is_empty()) {
            self.tracking.redescribe(id, told);
        }
        Ok(())
    }
}
