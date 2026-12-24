//! The advancements that plugins add to, as the plugin host reaches them.

use std::sync::Arc;

use super::{Sender, Worlds};
use crate::model::AdvancementBook;

impl Worlds {
    /// Gives the advancements that `host:advancements` adds to.
    pub fn set_advancement_book(&self, book: Arc<dyn AdvancementBook>) {
        if let Ok(mut held) = self.advancements.write() {
            *held = Some(book);
        }
    }

    /// The advancements, when this instance has them.
    #[must_use]
    pub fn advancement_book(&self) -> Option<Arc<dyn AdvancementBook>> {
        self.advancements.read().ok().and_then(|a| a.clone())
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
