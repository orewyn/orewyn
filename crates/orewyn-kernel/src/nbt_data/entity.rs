//! The data of an entity: its saved compound.

use uuid::Uuid;

use super::NbtCall;
use crate::kernel::tick::State;
use crate::model::Applied;

/// The keys that a change cannot touch: what the entity is, and its riders.
const FIXED: [&str; 2] = ["UUID", "Passengers"];

impl State {
    pub(super) fn entity_data_call(
        &mut self,
        uuid: Uuid,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        let id = self.any_by_uuid(uuid);
        // A cart is no entity of the store.
        if id.is_none()
            && let Some(done) = self.cart_data_call(uuid, call)
        {
            return done;
        }
        let saved = id.and_then(|id| Some((id, self.record(id)?)));
        let (id, saved) = saved.ok_or_else(|| format!("no entity {uuid}"))?;
        let health = self.entities.all.get(&id).and_then(|e| self.health_of(e));
        let format = self.worlds.item_data()?.format.clone();
        let format = format.ok_or("this instance has no vanilla data")?;
        let data = format.entity_data(&saved, health);
        let data = data.ok_or("the entity cannot be written")?;
        let new = match call.apply(&data, &FIXED)? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => return Ok(None),
            Applied::Changed(new, _) => new,
        };
        let new = format
            .entity_of_data(&saved, &new)
            .ok_or("an entity cannot be read from it")?;
        let numbers = [new.position, new.motion].map(<[f64; 3]>::from);
        let turn = <[f32; 2]>::from(new.rotation);
        if !numbers.as_flattened().iter().all(|v| v.is_finite())
            || !turn.iter().all(|v| v.is_finite())
        {
            return Err("a position, a motion and a rotation are finite".to_owned());
        }
        self.load_entity(id, &saved, &new);
        Ok(None)
    }
}
