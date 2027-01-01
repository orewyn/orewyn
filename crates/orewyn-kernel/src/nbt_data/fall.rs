//! The data of a falling block or primed TNT.

use uuid::Uuid;

use super::NbtCall;
use super::entity::finite;
use crate::kernel::tick::State;
use crate::kernel::tracking::air_metadata;
use crate::kernel::vehicle::chunk_at;
use crate::model::{AppearanceFormat, Applied};

/// The keys that a change cannot touch: which one it is, and its riders.
const FIXED: [&str; 2] = ["UUID", "Passengers"];

impl State {
    /// `host:nbt` on a falling block or primed TNT. `None` without one of this UUID.
    pub(super) fn fall_data_call(
        &mut self,
        uuid: Uuid,
        call: &NbtCall,
    ) -> Option<Result<Option<Vec<u8>>, String>> {
        let found = self.chunks.iter().find_map(|(world, chunks)| {
            let number = chunks.falls.find(world, uuid)?;
            Some((world.clone(), number))
        });
        let (world, number) = found?;
        Some(self.change_fall(&world, number, uuid, call))
    }

    fn change_fall(
        &mut self,
        world: &str,
        number: u64,
        uuid: Uuid,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        let format = self.player_settings.items.format.clone();
        let format = format.ok_or("this instance has no vanilla data")?;
        let chunks = self.chunks.get_mut(world);
        let chunks = chunks.ok_or("the world of the entity is gone")?;
        let blocks = chunks.registry_arc().ok_or("this instance has no blocks")?;
        let looks: &dyn AppearanceFormat = &*format;
        let faller = chunks.falls.get(number).ok_or("the entity is gone")?;
        let (old, before) = (faller.saved(), air_metadata(faller, Some(looks)));
        let data = format.fall_data(&blocks, &old, uuid);
        let data = data.ok_or("the entity cannot be written")?;
        let new = match call.apply(&data, &FIXED)? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => return Ok(None),
            Applied::Changed(new, _) => new,
        };
        let new = format
            .fall_of_data(&blocks, &old, &new)
            .ok_or("an entity cannot be read from it")?;
        finite(new.position.into(), new.motion.into(), [0.0; 2])?;
        if new.fuse.is_none() && new.state == chunks.air() {
            return Err("there is no falling block of air".to_owned());
        }
        // Where nothing is loaded, the next load of the chunk would not know of it.
        if chunks.full(chunk_at(new.position.into())).is_none() {
            return Err("the position is not loaded".to_owned());
        }
        let touched = chunks
            .falls
            .load(number, &new)
            .ok_or("the entity is gone")?;
        for chunk in touched {
            chunks.touch(chunk);
        }
        let faller = chunks.falls.get(number).ok_or("the entity is gone")?;
        let after = air_metadata(faller, Some(looks));
        if (new.state, new.fuse, after) != (old.state, old.fuse, before) {
            self.tracking.respawn_fall(world, number);
        }
        Ok(None)
    }
}
