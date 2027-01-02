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
        // Carts, boats, what is in the air and what is placed are no entities of the store.
        if id.is_none() {
            let done = self.cart_data_call(uuid, call);
            let done = done.or_else(|| self.boat_data_call(uuid, call));
            let done = done.or_else(|| self.fall_data_call(uuid, call));
            if let Some(done) = done.or_else(|| self.placed_data_call(uuid, call)) {
                return done;
            }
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
        finite(new.position.into(), new.motion.into(), new.rotation.into())?;
        self.load_entity(id, &saved, &new);
        Ok(None)
    }
}

/// Refuses a change that would put an entity nowhere.
pub(super) fn finite(position: [f64; 3], motion: [f64; 3], turn: [f32; 2]) -> Result<(), String> {
    let numbers = position.iter().chain(&motion);
    if numbers.copied().all(f64::is_finite) && turn.into_iter().all(f32::is_finite) {
        Ok(())
    } else {
        Err("a position, a motion and a rotation are finite".to_owned())
    }
}
