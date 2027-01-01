//! The events of a player's other acts
//! ([ADR-0580](../../../../docs/adr/ADR-0580-interact-and-more-player-acts.md)). Each can be
//! cancelled, and nothing happens until the answer.

use super::decl::{CANCEL, NUMBER, REASON, REFUSE_FIELDS, TEXT, event, value};
use alloc::string::String;
use alloc::vec::Vec;

use super::decisions::{FieldDef, Modifier, decide_fn};
use super::{Decisions, Value};
use crate::BlockPos;
use crate::handles::PlayerHandle;
pub use crate::world::orewyn::player::events::ExperienceCause;

/// `orewyn:player/step-on-block`: a player steps on a pressure plate or a tripwire, or
/// tramples farmland. A cancel leaves the block as it is until the player steps off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerStepOnBlock {
    /// The player.
    pub player: PlayerHandle,
    /// The block.
    pub block: BlockPos,
    /// Its ID, such as `minecraft:farmland`.
    pub block_id: String,
}

/// `orewyn:player/edit-sign`: a player finished the text of a sign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerEditSign {
    /// The player.
    pub player: PlayerHandle,
    /// The sign.
    pub block: BlockPos,
    /// Whether it is the front.
    pub front: bool,
    /// What was typed.
    pub lines: [String; 4],
}

/// `orewyn:player/rename-item`: a player typed a name at an anvil. A cancel keeps the name
/// that the anvil had, and a check that times out or traps counts as one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRenameItem {
    /// The player.
    pub player: PlayerHandle,
    /// The anvil.
    pub block: BlockPos,
    /// What was typed, at most 50 characters.
    pub name: String,
}

/// `orewyn:player/edit-book`: a player saves a book and quill, or signs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerEditBook {
    /// The player.
    pub player: PlayerHandle,
    /// The hotbar slot, 0 to 8, or 40 for the off hand.
    pub slot: u8,
    /// The text of each page.
    pub pages: Vec<String>,
    /// Set when the player signs the book.
    pub title: Option<String>,
}

/// `orewyn:player/take-lectern-book`: a player takes the book from a lectern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerTakeLecternBook {
    /// The player.
    pub player: PlayerHandle,
    /// The lectern.
    pub block: BlockPos,
    /// The book's ID.
    pub item: String,
}

/// `orewyn:player/enchant-item`: a player picks an offer of an enchanting table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerEnchantItem {
    /// The player.
    pub player: PlayerHandle,
    /// The table.
    pub block: BlockPos,
    /// The item's ID.
    pub item: String,
    /// The offer, 0 to 2.
    pub button: u8,
    /// The level that the offer asks for.
    pub level: u32,
    /// The levels that the press takes, 1 to 3.
    pub cost: u32,
}

/// `orewyn:player/experience`: a player gains or loses experience. A death takes all of it
/// without this event: see `orewyn:player/death`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerExperience {
    /// The player.
    pub player: PlayerHandle,
    /// Positive is a gain.
    pub amount: i64,
    /// Whether `amount` counts whole levels, as an enchantment and an anvil take them,
    /// rather than points.
    pub levels: bool,
    /// Why.
    pub cause: ExperienceCause,
}

/// `orewyn:player/creative-text`: a creative client puts or drops a stack that carries text.
/// A cancel leaves the slot as it was. A handler that traps or misses its deadline cancels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerCreativeText {
    /// The player.
    pub player: PlayerHandle,
    /// The item's ID.
    pub item: String,
    /// Every text on the stack that a player could have written.
    pub texts: Vec<String>,
    /// Whether the client drops the stack rather than puts it into a slot.
    pub dropped: bool,
}

/// The fields of the acts that have only `cancel`.
pub const ACT_FIELDS: &[FieldDef] = &[CANCEL];
/// The fields of `orewyn:player/edit-sign`.
pub const SIGN_FIELDS: &[FieldDef] = &[CANCEL, REASON, value("lines", TEXT)];
/// The fields of `orewyn:player/edit-book`.
pub const BOOK_FIELDS: &[FieldDef] = &[CANCEL, REASON, value("pages", TEXT), value("title", TEXT)];
/// The fields of `orewyn:player/rename-item`.
pub const RENAME_FIELDS: &[FieldDef] = &[CANCEL, REASON, value("name", TEXT)];
/// The fields of `orewyn:player/enchant-item`.
pub const ENCHANT_FIELDS: &[FieldDef] = &[CANCEL, value("cost", NUMBER)];
/// The fields of `orewyn:player/experience`.
pub const EXPERIENCE_FIELDS: &[FieldDef] = &[CANCEL, value("amount", NUMBER)];

event! {
    PlayerStepOnBlock => "orewyn:player/step-on-block", ACT_FIELDS;
    PlayerEditSign => "orewyn:player/edit-sign", SIGN_FIELDS;
    PlayerEditBook => "orewyn:player/edit-book", BOOK_FIELDS;
    PlayerRenameItem => "orewyn:player/rename-item", RENAME_FIELDS;
    PlayerTakeLecternBook => "orewyn:player/take-lectern-book", ACT_FIELDS;
    PlayerEnchantItem => "orewyn:player/enchant-item", ENCHANT_FIELDS;
    PlayerExperience => "orewyn:player/experience", EXPERIENCE_FIELDS;
    PlayerCreativeText => "orewyn:player/creative-text", REFUSE_FIELDS;
}

fn strings(lines: impl IntoIterator<Item = impl Into<String>>) -> Value {
    Value::Strings(lines.into_iter().map(Into::into).collect())
}

impl Decisions<PlayerEditSign> {
    decide_fn!(
        /// Puts these lines on the sign. The host refuses more than four lines and fills up fewer.
        set_lines, SIGN_FIELDS, "lines", value Set(Vec<String>) => strings);
    decide_fn!(
        /// Puts these lines on the sign. The host refuses more than four lines and fills up fewer.
        override_lines, SIGN_FIELDS, "lines", value Override(Vec<String>) => strings);
}

impl Decisions<PlayerRenameItem> {
    decide_fn!(
        /// Gives what the anvil makes this name, of at most 50 characters.
        set_name, RENAME_FIELDS, "name", into Set(impl Into<String>) => Value::Str);
    decide_fn!(
        /// Gives the name at override rank.
        override_name, RENAME_FIELDS, "name", into Override(impl Into<String>) => Value::Str);
}

impl Decisions<PlayerEditBook> {
    decide_fn!(
        /// Writes these pages into the book: at most 100 of 1024 characters.
        set_pages, BOOK_FIELDS, "pages", value Set(Vec<String>) => strings);
    decide_fn!(
        /// Writes these pages at override rank.
        override_pages, BOOK_FIELDS, "pages", value Override(Vec<String>) => strings);
    decide_fn!(
        /// Signs the book with this title, of at most 32 characters. It does nothing to
        /// a book that is only saved.
        set_title, BOOK_FIELDS, "title", into Set(impl Into<String>) => Value::Str);
    decide_fn!(
        /// Signs the book with this title at override rank.
        override_title, BOOK_FIELDS, "title", into Override(impl Into<String>) => Value::Str);
}

macro_rules! number {
    ($event:ident, $fields:ident, $field:literal, $set:ident, $over:ident, $modify:ident) => {
        impl Decisions<$event> {
            decide_fn!(
                /// Sets the number.
                $set, $fields, $field, value Set(i64) => Value::Int);
            decide_fn!(
                /// Sets the number at override rank.
                $over, $fields, $field, value Override(i64) => Value::Int);

            /// Changes the number.
            #[must_use]
            pub fn $modify(self, modifier: Modifier) -> Self {
                self.add_op($fields, $field, super::Op::Modify(modifier))
            }
        }
    };
}

number!(
    PlayerEnchantItem,
    ENCHANT_FIELDS,
    "cost",
    set_cost,
    override_cost,
    modify_cost
);
number!(
    PlayerExperience,
    EXPERIENCE_FIELDS,
    "amount",
    set_amount,
    override_amount,
    modify_amount
);
