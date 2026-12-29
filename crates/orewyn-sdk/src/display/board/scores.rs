//! The numbers under names and in the tab list.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::text::Text;
use crate::world::host::display::write;

/// Numbers as `host:display` takes them: a name and a number a line.
fn numbers(scores: &[(&str, i32)]) -> String {
    let lines: Vec<_> = scores
        .iter()
        .map(|(name, score)| format!("{name} {score}"))
        .collect();
    lines.join("\n")
}

impl Ctx {
    /// Shows a number under the name tags of the named players, followed
    /// by `title`. Each call replaces all numbers. The last call wins.
    ///
    /// # Errors
    ///
    /// When the handle is stale, a name is empty or has a space, or there
    /// are more than 1024 numbers.
    pub fn below_name(
        &mut self,
        player: PlayerHandle,
        title: impl Into<Text>,
        scores: &[(&str, i32)],
    ) -> Result<(), Error> {
        Ok(write::below_name(
            player.to_wit(),
            &title.into().to_wire(),
            &numbers(scores),
        )?)
    }

    /// Takes the numbers under names away.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn clear_below_name(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(write::clear_below_name(player.to_wit())?)
    }

    /// The same as [`Ctx::below_name`] for the numbers beside the names in
    /// the tab list.
    ///
    /// # Errors
    ///
    /// As [`Ctx::below_name`].
    pub fn list_scores(
        &mut self,
        player: PlayerHandle,
        scores: &[(&str, i32)],
    ) -> Result<(), Error> {
        Ok(write::list_scores(player.to_wit(), &numbers(scores))?)
    }

    /// Takes the numbers of the tab list away.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn clear_list_scores(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(write::clear_list_scores(player.to_wit())?)
    }
}
