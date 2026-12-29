//! The sidebar.

use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::text::Text;
use crate::world::host::display::write;

impl Ctx {
    /// Shows the sidebar, or changes it: a title and at most 15 lines,
    /// top first. The sidebar is one place: the last call wins.
    ///
    /// # Errors
    ///
    /// When the handle is stale or there are more than 15 lines.
    pub fn sidebar(
        &mut self,
        player: PlayerHandle,
        title: impl Into<Text>,
        lines: impl IntoIterator<Item = impl Into<Text>>,
    ) -> Result<(), Error> {
        let lines: Vec<Text> = lines.into_iter().map(Into::into).collect();
        let wire = texts(lines.iter());
        Ok(write::sidebar(
            player.to_wit(),
            &title.into().to_wire(),
            &wire,
        )?)
    }

    /// The same as [`Ctx::sidebar`], with a text of its own at the right
    /// of each line, where a score shows. An empty text shows nothing.
    ///
    /// # Errors
    ///
    /// When the handle is stale or there are more than 15 lines.
    pub fn scored_sidebar(
        &mut self,
        player: PlayerHandle,
        title: impl Into<Text>,
        lines: impl IntoIterator<Item = (impl Into<Text>, impl Into<Text>)>,
    ) -> Result<(), Error> {
        let lines: Vec<(Text, Text)> = lines
            .into_iter()
            .map(|(left, right)| (left.into(), right.into()))
            .collect();
        let left = texts(lines.iter().map(|l| &l.0));
        let right = texts(lines.iter().map(|l| &l.1));
        Ok(write::scored_sidebar(
            player.to_wit(),
            &title.into().to_wire(),
            &left,
            &right,
        )?)
    }

    /// Takes the sidebar away.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn clear_sidebar(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(write::clear_sidebar(player.to_wit())?)
    }
}

/// Texts as `host:display` takes a list of them.
fn texts<'a>(texts: impl Iterator<Item = &'a Text>) -> Vec<u8> {
    let mut wire = Vec::new();
    for text in texts {
        let bytes = text.to_wire();
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        wire.extend_from_slice(&len.to_le_bytes());
        wire.extend_from_slice(&bytes);
    }
    wire
}
