//! Reads many entities of a plugin in one look.

use std::sync::Arc;

use super::{EntityView, Sender, Worlds, lock_err};
use crate::plugin::contracts::Handle;

impl Worlds {
    /// What `read` makes of each entity with one of `numbers` in a world, in order.
    ///
    /// # Errors
    ///
    /// A handle that is not a world.
    pub(crate) fn read_entities_of<T>(
        &self,
        by: &Sender<'_>,
        world: Handle,
        numbers: &[u32],
        mut read: impl FnMut(Option<&EntityView>) -> T,
    ) -> Result<Vec<T>, String> {
        let mut key = self.entity_key(by, world, 0)?;
        let views = self.entity_views.read().map_err(|_| lock_err())?;
        Ok(numbers
            .iter()
            .map(|number| {
                key.number = *number;
                read(views.get(&key).map(Arc::as_ref))
            })
            .collect())
    }
}
