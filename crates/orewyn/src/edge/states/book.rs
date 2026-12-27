//! Opening written books: the one that a player holds, and a plugin's. The client only opens a book that it holds, so the held slot
//! shows one while the book opens and then holds its own item again
//! ([ADR-0377](../../../../../docs/adr/ADR-0377-books-and-sign-editors-with-nothing-in-the-world.md)).

use std::time::Instant;

use crate::model::{BookView, Hand};
use crate::protocol::generated::play::clientbound::{OpenBook, SetPlayerInventory};
use crate::protocol::generated::types::{InteractionHand, ItemStack as Wire};
use crate::protocol::{Nbt, NbtCompound, NbtList, VarInt, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::items::wire;
use crate::edge::states::message_clicks::MessageClicks;
use crate::edge::states::world::{node, setup};

/// The stack of the written book with these pages.
fn book(ctx: &EdgeContext, pages: &[Nbt]) -> Result<Wire, EdgeError> {
    let missing = || EdgeError::Setup("no written book in the data".into());
    let item = ctx
        .components
        .id("item", "written_book")
        .ok_or_else(missing)?;
    let raw = |value: Nbt| Nbt::Compound(NbtCompound::new().with("raw", value));
    let list = NbtList::new(pages.iter().cloned().map(raw).collect()).map_err(|e| setup(&e))?;
    let content = NbtCompound::new()
        .with("title", raw(Nbt::String(String::new())))
        .with("author", Nbt::String(String::new()))
        .with("pages", Nbt::List(list));
    let stored = NbtCompound::new().with("minecraft:written_book_content", Nbt::Compound(content));
    Ok(Wire::Stack {
        count: VarInt(1),
        item: VarInt(item),
        components: ctx.components.patch(&stored),
    })
}

/// Opens the written book that the client holds in `hand`.
pub(crate) async fn read(io: &mut Io<marker::Play>, hand: Hand) -> Result<(), EdgeError> {
    let hand = match hand {
        Hand::Main => InteractionHand::MainHand,
        Hand::Off => InteractionHand::OffHand,
    };
    io.send(&OpenBook { hand }).await
}

/// Opens the book. Its plugin clicks are offered as those of a message are.
pub(crate) async fn open(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    clicks: &mut MessageClicks,
    view: BookView,
) -> Result<(), EdgeError> {
    let now = Instant::now();
    let pages = view
        .pages
        .into_iter()
        .map(|mut page| {
            clicks.offer(&mut page, now);
            node(&page)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let slot = VarInt(view.slot.into());
    let item = book(ctx, &pages)?;
    io.send(&SetPlayerInventory { slot, item }).await?;
    io.send(&OpenBook {
        hand: InteractionHand::MainHand,
    })
    .await?;
    let item = wire(&ctx.components, view.held.as_ref());
    io.send(&SetPlayerInventory { slot, item }).await
}
