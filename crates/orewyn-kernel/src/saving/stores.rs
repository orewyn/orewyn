//! What a tick asks of the stores that work beside it.

use uuid::Uuid;

use crate::kernel::tick::State;

impl State {
    /// Lets the stores read ahead for a login that was accepted.
    pub(crate) fn expect_player(&self, uuid: Uuid) {
        if let Some(store) = &self.player_settings.store {
            store.coming(uuid);
        }
        if let Some(advancements) = &self.player_settings.advancements {
            advancements.coming(uuid);
        }
    }

    pub(crate) fn forget_expected(&self, uuid: Uuid) {
        if let Some(store) = &self.player_settings.store {
            store.not_coming(uuid);
        }
        if let Some(advancements) = &self.player_settings.advancements {
            advancements.not_coming(uuid);
        }
    }

    /// Waits until the stores have written what they were given.
    pub(super) fn flush_player_files(&self) {
        if let Some(store) = &self.player_settings.store {
            store.flush();
        }
        if let Some(advancements) = &self.player_settings.advancements {
            advancements.flush();
        }
    }

    pub(super) fn retry_player_files(&self) {
        if let Some(store) = &self.player_settings.store {
            store.retry();
        }
        if let Some(advancements) = &self.player_settings.advancements {
            advancements.retry();
        }
    }
}
