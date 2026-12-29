//! The book and the sign editor of `host:dialogs/write`.

use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::text::Text;
use crate::text::wire::block;
use crate::world::host::dialogs::write;

impl Ctx {
    /// Opens a written book with these pages, 1 to 100 of them, without giving the player
    /// an item. A page is a plain string or a [`Text`], which has styles, hover texts and clicks. A
    /// [`Text::on_click`] on a page raises `orewyn:player/message-click`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn rules(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ///     ctx.open_book(player, ["Rule one: be kind."])
    /// }
    /// # let _ = rules;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, the book has no page or too many, or is over 256 KiB.
    pub fn open_book(
        &mut self,
        player: PlayerHandle,
        pages: impl IntoIterator<Item = impl Into<Text>>,
    ) -> Result<(), Error> {
        let pages: Vec<Text> = pages.into_iter().map(Into::into).collect();
        let count = u8::try_from(pages.len()).map_err(|_| Error::new("a book has 100 pages"))?;
        let mut out = alloc::vec![count];
        for page in &pages {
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
