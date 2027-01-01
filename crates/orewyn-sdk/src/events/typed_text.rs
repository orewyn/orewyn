//! One handler for every text that a player types: `#[orewyn::moderate]`
//! ([ADR-3526](../../../../docs/adr/ADR-3526-one-handler-moderates-every-typed-text.md)).

use alloc::string::String;
use alloc::vec::Vec;

use super::decisions::decide_fn;
use super::decl::REFUSE_FIELDS;
use super::{
    BOOK_FIELDS, CHAT_FIELDS, COMMAND_FIELDS, Decision, Decisions, DialogValue, RENAME_FIELDS,
    Raised, SIGN_FIELDS, Value,
};
use crate::handles::PlayerHandle;
use crate::text::Text;

/// Where a player typed a text. A new version of Orewyn can add a kind: a plugin that is
/// built again with its SDK gets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextKind {
    /// A chat message (`orewyn:player/chat`). It can be replaced.
    Chat,
    /// A command line, without its `/` (`orewyn:player/command`).
    Command,
    /// The four lines of a sign (`orewyn:player/edit-sign`). They can be replaced.
    Sign,
    /// The pages of a book, then its title if it is signed (`orewyn:player/edit-book`). They
    /// can be replaced.
    Book,
    /// A name typed at an anvil (`orewyn:player/rename-item`). It can be replaced.
    ItemName,
    /// The texts of an item from a creative client (`orewyn:player/creative-text`).
    CreativeItem,
    /// The text field of a plugin's menu (`orewyn:player/menu-text`).
    MenuField,
    /// The texts of a plugin's dialog (`orewyn:player/dialog-answer`).
    Dialog,
    /// The lines of a plugin's sign editor (`orewyn:player/sign-answer`).
    SignEditor,
    /// The payload, as SNBT, of a `custom` click that the client makes, as of a dialog of a
    /// data pack (`orewyn:player/custom-click`).
    CustomClick,
}

/// What a player typed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TypedText {
    /// Who typed it.
    pub player: PlayerHandle,
    /// Where.
    pub kind: TextKind,
    /// Each text: one message, four lines of a sign, the pages of a book and so on. It is
    /// never empty.
    pub texts: Vec<String>,
}

/// What a `#[orewyn::moderate]` handler answers.
// closed: the three answers of a moderator
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// The text goes on.
    Allow,
    /// These texts take its place, one for each of [`TypedText::texts`]. Only [`TextKind`]s
    /// that say so can be replaced: any other, or another number of texts, is refused.
    Replace(Vec<String>),
    /// The text goes nowhere, and the player is told the reason.
    Refuse(Text),
}

impl Verdict {
    /// [`Verdict::Refuse`] with a plain string or a styled [`Text`].
    #[must_use]
    pub fn refuse(reason: impl Into<Text>) -> Self {
        Self::Refuse(reason.into())
    }
}

impl TypedText {
    /// The text that `raised` carries, if a player typed one.
    #[must_use]
    pub fn of(raised: &Raised) -> Option<Self> {
        let one = |s: &String| Vec::from([s.clone()]);
        let (player, kind, texts) = match raised {
            Raised::PlayerChat(e) => (e.player, TextKind::Chat, one(&e.message)),
            Raised::PlayerCommand(e) => (e.player?, TextKind::Command, one(&e.line)),
            Raised::PlayerEditSign(e) => (e.player, TextKind::Sign, e.lines.to_vec()),
            Raised::PlayerEditBook(e) => {
                let texts = e.pages.iter().chain(&e.title).cloned().collect();
                (e.player, TextKind::Book, texts)
            }
            Raised::PlayerRenameItem(e) => (e.player, TextKind::ItemName, one(&e.name)),
            Raised::PlayerCreativeText(e) => (e.player, TextKind::CreativeItem, e.texts.clone()),
            Raised::PlayerMenuText(e) => (e.player, TextKind::MenuField, one(&e.text)),
            Raised::PlayerDialogAnswer(e) => {
                let texts = e.values.iter().filter_map(|(_, value)| match value {
                    DialogValue::Text(t) => Some(t.clone()),
                    _ => None,
                });
                (e.player, TextKind::Dialog, texts.collect())
            }
            Raised::PlayerSignAnswer(e) => (e.player, TextKind::SignEditor, e.lines.to_vec()),
            // A sign holds what a click on it carries: the player did not type it.
            Raised::PlayerCustomClick(e) if e.sign.is_none() => {
                let texts = e.payload.iter().cloned().collect();
                (e.player, TextKind::CustomClick, texts)
            }
            _ => return None,
        };
        (!texts.is_empty()).then_some(Self {
            player,
            kind,
            texts,
        })
    }
}

/// The decisions that put `texts` in the place of what `raised` carries, or `None` when it
/// cannot be replaced like that.
fn replaced(raised: &Raised, mut texts: Vec<String>) -> Option<Vec<Decision>> {
    if TypedText::of(raised)?.texts.len() != texts.len() {
        return None;
    }
    Some(match raised {
        Raised::PlayerChat(_) => Decisions::<super::PlayerChat>::new()
            .set_message(texts.pop()?)
            .into_list(),
        Raised::PlayerEditSign(_) => Decisions::<super::PlayerEditSign>::new()
            .set_lines(texts)
            .into_list(),
        Raised::PlayerEditBook(e) => {
            let title = e.title.as_ref().and_then(|_| texts.pop());
            let pages = Decisions::<super::PlayerEditBook>::new().set_pages(texts);
            match title {
                Some(t) => pages.set_title(t).into_list(),
                None => pages.into_list(),
            }
        }
        Raised::PlayerRenameItem(_) => Decisions::<super::PlayerRenameItem>::new()
            .set_name(texts.pop()?)
            .into_list(),
        _ => return None,
    })
}

/// A refusal of an event that carries typed text. Its builder is the same for each.
fn refusal(reason: Text) -> Vec<Decision> {
    Decisions::<super::PlayerChat>::new()
        .cancel()
        .set_refusal(reason)
        .into_list()
}

/// What `#[orewyn::moderate]` does with an event: asks `check` about its text and turns the
/// verdict into decisions. `None` for an event that is none of these.
#[doc(hidden)]
pub fn moderate(
    ctx: &mut crate::Ctx,
    raised: &Raised,
    check: impl FnOnce(&mut crate::Ctx, &TypedText) -> Verdict,
) -> Option<Vec<Decision>> {
    let Some(text) = TypedText::of(raised) else {
        // A line of the console, a click on a sign, or a dialog, book or click with no text:
        // nothing to check.
        return matches!(
            raised,
            Raised::PlayerCommand(_)
                | Raised::PlayerCustomClick(_)
                | Raised::PlayerDialogAnswer(_)
                | Raised::PlayerEditBook(_)
        )
        .then(Vec::new);
    };
    Some(match check(ctx, &text) {
        Verdict::Allow => Vec::new(),
        Verdict::Replace(texts) => {
            replaced(raised, texts).unwrap_or_else(|| refusal("Your text was not allowed".into()))
        }
        Verdict::Refuse(reason) => refusal(reason),
    })
}

/// `set_refusal` for each event with typed text.
macro_rules! reason {
    ($($event:ident $fields:ident;)*) => {$(
        impl Decisions<super::$event> {
            decide_fn!(
                /// What the player is told when the text is refused: add it to
                /// [`cancel`](Decisions::cancel).
                set_refusal, $fields, "reason", into Set(impl Into<Text>) => Value::Text);
        }
    )*};
}

reason! {
    PlayerChat CHAT_FIELDS;
    PlayerCommand COMMAND_FIELDS;
    PlayerEditSign SIGN_FIELDS;
    PlayerEditBook BOOK_FIELDS;
    PlayerRenameItem RENAME_FIELDS;
    PlayerCreativeText REFUSE_FIELDS;
    PlayerMenuText REFUSE_FIELDS;
    PlayerDialogAnswer REFUSE_FIELDS;
    PlayerSignAnswer REFUSE_FIELDS;
    PlayerCustomClick REFUSE_FIELDS;
}
