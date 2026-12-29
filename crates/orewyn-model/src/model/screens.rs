//! The screens that a plugin opens without anything in the world: a written book and a sign
//! editor ([ADR-0377](../../../../docs/adr/ADR-0377-books-and-sign-editors-with-nothing-in-the-world.md)).

use crate::model::item::ItemStack;
use crate::model::{SignLines, Text};

/// The most pages of a book, as vanilla's written book.
pub const BOOK_PAGES: usize = 100;

/// A book to open on a client.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BookView {
    /// The pages, first one first.
    pub pages: Vec<Text>,
    /// The hotbar slot that the player holds, which shows the book while it opens.
    pub slot: u8,
    /// What that slot really holds.
    pub held: Option<ItemStack>,
}

/// What a player typed in a sign editor that a plugin opened.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SignAnswer {
    /// The plugin that opened the editor.
    pub plugin: String,
    /// The plugin's number for the editor.
    pub editor: u32,
    /// The four lines, top first.
    pub lines: SignLines,
}

/// What the kernel shows of the screen of a block.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BlockScreen {
    /// Opens the sign editor on one face of a sign.
    SignEditor {
        /// The sign.
        pos: [i32; 3],
        /// Whether it is the front face.
        front: bool,
    },
    /// The whole block entity of a command block, which its screen waits for.
    CommandBlock {
        /// The block.
        pos: [i32; 3],
        /// Its block entity, as network NBT.
        data: Vec<u8>,
    },
}
