//! The book and the sign editor of `host:dialogs/write`.

use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::text::Text;
use crate::world::host::dialogs::write;

/// Bytes with their four-byte length.
fn block(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(bytes);
}

impl Ctx {
    /// Opens a written book with these pages, 1 to 100 of them, without giving the player
    /// an item. A page is a [`Text`], so it has styles, hover texts and clicks. A
    /// [`Text::on_click`] on a page raises `orewyn:player/message-click`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn rules(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ///     ctx.open_book(player, &[text!("Rule one: be kind.")])
    /// }
    /// # let _ = rules;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, the book has no page or too many, or is over 256 KiB.
    pub fn open_book(&mut self, player: PlayerHandle, pages: &[Text]) -> Result<(), Error> {
        let count = u8::try_from(pages.len()).map_err(|_| Error::new("a book has 100 pages"))?;
        let mut out = alloc::vec![count];
        for page in pages {
            block(&mut out, &page.to_wire());
        }
        Ok(write::open_book(player.to_wit(), &out)?)
    }

    /// Opens a sign editor with these lines, without a sign in the world. What the player
    /// leaves in it raises `orewyn:player/sign-answer` with this number. A player has one
    /// editor at a time: the last call wins.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn ask(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ///     ctx.open_sign_editor(player, 1, ["", "^^^^", "Type a name", ""])
    /// }
    /// # let _ = ask;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale or a line is over 384 bytes.
    pub fn open_sign_editor(
        &mut self,
        player: PlayerHandle,
        number: u32,
        lines: [&str; 4],
    ) -> Result<(), Error> {
        let mut out = Vec::new();
        for line in lines {
            block(&mut out, line.as_bytes());
        }
        Ok(write::open_sign_editor(player.to_wit(), number, &out)?)
    }
}
