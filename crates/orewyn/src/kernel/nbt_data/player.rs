//! The data of an online player: its player file, with what the running world knows now.

use uuid::Uuid;

use super::NbtCall;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Applied, overlay, without};

/// The keys that a change cannot touch.
const FIXED: [&str; 3] = ["UUID", "DataVersion", "SelectedItem"];

impl State {
    pub(super) fn player_data_call(
        &mut self,
        uuid: Uuid,
        entity: EntityId,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        let store = self.player_settings.store.clone();
        let store = store.ok_or("this instance keeps no player data")?;
        let old = self.saved_now(entity);
        let old = old.ok_or("the player is not in a world yet")?;
        // The file as a save would write it now, with the two keys that only the data has.
        let format = self.worlds.item_data()?.format.clone();
        let format = format.ok_or("this instance has no vanilla data")?;
        let now = format.player_data(&old, uuid);
        let data = overlay(&store.nbt(uuid, &old)?, &now, &["UUID", "SelectedItem"])?;
        let new = match call.action.apply(&call.path, &data, &FIXED)? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => return Ok(None),
            // It only repeats a slot of the inventory.
            Applied::Changed(new) => without(&new, "SelectedItem")?,
        };
        if self.deaths.is_dead(entity) {
            return Err("the player is dead".to_owned());
        }
        let new = store.set_nbt(uuid, &new)?;
        self.load_player_changes(entity, &old, &new);
        Ok(None)
    }
}
