//! The advancements and statistics, as the plugin host reaches them.

use std::sync::{Arc, OnceLock, RwLock};

use super::{Sender, Worlds};
use crate::model::AdvancementBook;
use crate::model::statistics::StatIds;

/// What the instance has of players' progress, given as the worlds are made.
#[derive(Debug, Default)]
pub(super) struct Progress {
    book: RwLock<Option<Arc<dyn AdvancementBook>>>,
    statistics: OnceLock<Arc<StatIds>>,
}

impl Worlds {
    /// Gives the advancements that `host:advancements` adds to.
    pub fn set_advancement_book(&self, book: Arc<dyn AdvancementBook>) {
        if let Ok(mut held) = self.progress.book.write() {
            *held = Some(book);
        }
    }

    /// The advancements, when this instance has them.
    #[must_use]
    pub fn advancement_book(&self) -> Option<Arc<dyn AdvancementBook>> {
        self.progress.book.read().ok().and_then(|a| a.clone())
    }

    /// Gives the statistics that `host:progress` names.
    pub fn set_statistic_ids(&self, ids: Arc<StatIds>) {
        // Given once, as the worlds are made.
        let _ = self.progress.statistics.set(ids);
    }

    /// The statistics that there are, when this instance knows them.
    #[must_use]
    pub fn statistic_ids(&self) -> Option<Arc<StatIds>> {
        self.progress.statistics.get().cloned()
    }

    /// Adds an advancement of the calling plugin.
    ///
    /// # Errors
    ///
    /// The instance has no advancements, or this one is not one it can award.
    pub(crate) fn add_advancement(
        &self,
        by: &Sender<'_>,
        id: &str,
        json: &str,
    ) -> Result<(), String> {
        let book = self.advancement_book();
        let book = book.ok_or("this instance has no advancements")?;
        book.add(by.plugin, id, json)
    }
}
