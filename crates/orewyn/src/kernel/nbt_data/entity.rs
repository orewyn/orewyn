//! The data of an entity: its saved compound.

use uuid::Uuid;

use super::{Applied, NbtCall, apply};
use crate::kernel::tick::State;
use crate::model::{MAX_DATA_BYTES, compound};
use crate::wire::encode_to_vec;

/// The keys that a change cannot touch: what the entity is, and its riders.
const FIXED: [&str; 3] = ["id", "UUID", "Passengers"];

impl State {
    pub(super) fn entity_data_call(
        &mut self,
        uuid: Uuid,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        let id = self.any_by_uuid(uuid);
        let saved = id.and_then(|id| Some((id, self.record(id)?)));
        let (id, mut saved) = saved.ok_or_else(|| format!("no entity {uuid}"))?;
        // A mob that no hit reached has the health of its type, which vanilla writes.
        let entity = self.entities.all.get(&id).filter(|e| e.has_body());
        saved.health = saved
            .health
            .or_else(|| entity.and_then(|e| self.health_of(e)));
        let format = self.worlds.item_data()?.format.clone();
        let format = format.ok_or("this instance has no vanilla data")?;
        let data = compound(&format.entity_nbt(&saved)?)?;
        let new = match apply(&data, call, &FIXED)? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => return Ok(None),
            Applied::Changed(new) => encode_to_vec(&new),
        };
        if new.len() > MAX_DATA_BYTES {
            return Err(format!("an entity holds at most {MAX_DATA_BYTES} bytes"));
        }
        let new = format
            .entity_of_nbt(&new)
            .ok_or("an entity cannot be read from it")?;
        self.load_entity(id, &saved, &new);
        Ok(None)
    }
}
