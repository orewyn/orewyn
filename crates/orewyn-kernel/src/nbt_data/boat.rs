//! The data of a boat or raft.

use orewyn_shared::world::SavedBoat;
use uuid::Uuid;

use super::NbtCall;
use super::entity::finite;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Vehicle as _, chunk_at};
use crate::model::{AppearanceFormat, Applied, changed_looks};

/// The keys that a change cannot touch: which boat it is, and its riders.
const FIXED: [&str; 2] = ["UUID", "Passengers"];

impl State {
    /// `host:nbt` on a boat. `None` without a boat of this UUID.
    pub(super) fn boat_data_call(
        &mut self,
        uuid: Uuid,
        call: &NbtCall,
    ) -> Option<Result<Option<Vec<u8>>, String>> {
        let found = self.chunks.iter().find_map(|(world, chunks)| {
            let number = chunks.boats.find(world, uuid)?;
            Some((world.clone(), number))
        });
        let (world, number) = found?;
        Some(self.change_boat(&world, number, uuid, call))
    }

    fn change_boat(
        &mut self,
        world: &str,
        number: u64,
        uuid: Uuid,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        let format = self.player_settings.items.format.clone();
        let format = format.ok_or("this instance has no vanilla data")?;
        let chunks = self.chunks.get(world);
        let boat = chunks.and_then(|c| c.boats.get(number));
        let old = boat.ok_or("the boat is gone")?.saved();
        let data = format.boat_data(&old, uuid);
        let data = data.ok_or("the boat cannot be written")?;
        let new = match call.apply(&data, &FIXED)? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => return Ok(None),
            Applied::Changed(new, _) => new,
        };
        let new = format
            .boat_of_data(&old, &new)
            .ok_or("a boat cannot be read from it")?;
        finite(new.position.into(), new.motion.into(), new.rotation.into())?;
        self.load_boat(world, number, &new)?;
        Ok(None)
    }

    /// Puts `new` onto the boat `number`, and shows what of its looks changed.
    fn load_boat(&mut self, world: &str, number: u64, new: &SavedBoat) -> Result<(), String> {
        let id = self.tracking.boat_id(world, number);
        let format = self.player_settings.items.format.clone();
        let format = format.as_deref().map(|f| -> &dyn AppearanceFormat { f });
        let chunks = self.chunks.get_mut(world);
        let chunks = chunks.ok_or("the world of the boat is gone")?;
        let to = chunk_at(new.position.into());
        // Where nothing is loaded, the next load of the chunk would not know of it.
        if chunks.full(to).is_none() {
            return Err("the position is not loaded".to_owned());
        }
        let mut boat = chunks.boats.take(number).ok_or("the boat is gone")?;
        let from = chunk_at(boat.position);
        let before = boat.metadata(format);
        boat.load(new);
        let after = boat.metadata(format);
        let kind = boat.kind.id().trim_start_matches("minecraft:");
        let told = changed_looks(kind, &before, after);
        chunks.boats.put(number, boat);
        chunks.touch(from);
        chunks.touch(to);
        if let Some(id) = id.filter(|_| !told.is_empty()) {
            self.tracking.redescribe(id, told);
        }
        Ok(())
    }
}
