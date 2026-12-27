//! The data of an online player: its player file, with what the running world knows now.

use uuid::Uuid;

use super::{Applied, NbtCall, apply};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{MAX_DATA_BYTES, compound};
use crate::wire::encode_to_vec;

impl State {
    pub(super) fn player_data_call(
        &mut self,
        uuid: Uuid,
        entity: EntityId,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        let store = self.player_settings.store.clone();
        let store = store.ok_or("this instance keeps no player data")?;
        let old = self.saved_player_now(entity);
        let old = old.ok_or("the player is not in a world yet")?;
        let data = compound(&store.nbt(uuid, &old)?)?;
        let new = match apply(&data, call, &["UUID", "DataVersion"])? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => return Ok(None),
            Applied::Changed(new) => encode_to_vec(&new),
        };
        if new.len() > MAX_DATA_BYTES {
            return Err(format!("a player holds at most {MAX_DATA_BYTES} bytes"));
        }
        if self.deaths.is_dead(entity) {
            return Err("the player is dead".to_owned());
        }
        let new = store.set_nbt(uuid, &new)?;
        self.load_player_changes(entity, &old, &new);
        Ok(None)
    }
}
