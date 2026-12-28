//! Dialogs: vanilla's screens with text, items, inputs and buttons
//! (`host:dialogs/write`). A click on a button that answers raises
//! `orewyn:player/dialog-answer`. Each call applies after this tick's calls.
//! The same calls open a written book and a sign editor with nothing in the world:
//! `ctx.open_book` and `ctx.open_sign_editor`.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn ask(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let form = Dialog::new(text!("Join the game"))
//!         .body(Text::plain("Pick a team."))
//!         .input(DialogInput::text("nick", text!("Nickname"), 16))
//!         .input(DialogInput::choice("team", text!("Team"), [("red", text!("Red"))]))
//!         .button(text!("Play"))
//!         .button(DialogButton::new(text!("Rules")).open_url("https://example.org/rules"));
//!     ctx.show_dialog(player, 1, &form)
//! }
//! # let _ = ask;
//! ```
//!
//! [`Dialog::new`] makes a screen with any number of buttons. The other types
//! of vanilla are [`Dialog::notice`], [`Dialog::confirmation`],
//! [`Dialog::list`] and [`Dialog::server_links`].

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::items::Item;
use crate::text::Text;

mod button;
#[cfg(orewyn_worlds)]
mod calls;
mod input;
#[cfg(orewyn_worlds)]
mod screens;

pub use button::DialogButton;
pub use input::DialogInput;

/// What the client does with the screen after a button.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum AfterAction {
    /// Closes it. The dialog answers once.
    #[default]
    Close,
    /// Keeps it, so it answers again. Such a dialog does not pause the game.
    None,
    /// Waits until the plugin shows another dialog or closes this one.
    Wait,
}

#[derive(Debug, Clone, PartialEq)]
enum Body {
    Message(Text),
    Item {
        item: Box<Item>,
        description: Option<Text>,
        /// Count and damage bar, then tooltip.
        flags: u8,
    },
}

#[derive(Debug, Clone, PartialEq)]
enum Type {
    Buttons,
    Notice(Box<DialogButton>),
    Confirmation(Box<[DialogButton; 2]>),
    List(Vec<(u32, Dialog)>),
    ServerLinks,
}

/// A dialog: a title, a body, inputs and buttons.
#[derive(Debug, Clone, PartialEq)]
pub struct Dialog {
    title: Text,
    external_title: Option<Text>,
    body: Vec<Body>,
    inputs: Vec<DialogInput>,
    escape: bool,
    pause: bool,
    after: AfterAction,
    kind: Type,
    buttons: Vec<DialogButton>,
    exit: Option<Box<DialogButton>>,
}

impl Dialog {
    const fn of(title: Text, kind: Type) -> Self {
        Self {
            title,
            external_title: None,
            body: Vec::new(),
            inputs: Vec::new(),
            escape: true,
            pause: true,
            after: AfterAction::Close,
            kind,
            buttons: Vec::new(),
            exit: None,
        }
    }

    /// An empty dialog of buttons (`multi_action`). Add at least one button.
    #[must_use]
    pub const fn new(title: Text) -> Self {
        Self::of(title, Type::Buttons)
    }

    /// A message with one button (`notice`).
    #[must_use]
    pub fn notice(title: Text, button: impl Into<DialogButton>) -> Self {
        Self::of(title, Type::Notice(Box::new(button.into())))
    }

    /// A question with two buttons (`confirmation`). The answer counts `yes` as
    /// 0 and `no` as 1. Escape presses `no`.
    #[must_use]
    pub fn confirmation(
        title: Text,
        yes: impl Into<DialogButton>,
        no: impl Into<DialogButton>,
    ) -> Self {
        let buttons = Box::new([yes.into(), no.into()]);
        Self::of(title, Type::Confirmation(buttons))
    }

    /// A button for each of these dialogs (`dialog_list`), each with its number,
    /// labelled with its [`Dialog::external_title`].
    #[must_use]
    pub fn list(title: Text, dialogs: impl IntoIterator<Item = (u32, Self)>) -> Self {
        Self::of(title, Type::List(dialogs.into_iter().collect()))
    }

    /// The server links that the player has (`server_links`).
    #[must_use]
    pub const fn server_links(title: Text) -> Self {
        Self::of(title, Type::ServerLinks)
    }

    /// The label of a button that leads here, in place of the title.
    #[must_use]
    pub fn external_title(mut self, title: Text) -> Self {
        self.external_title = Some(title);
        self
    }

    /// Adds a paragraph above the inputs. A body has at most 32 parts.
    #[must_use]
    pub fn body(mut self, line: Text) -> Self {
        self.body.push(Body::Message(line));
        self
    }

    /// Adds an item to the body, with its count, damage bar and tooltip.
    #[must_use]
    pub fn item(mut self, item: Item, description: Option<Text>) -> Self {
        self.body.push(Body::Item {
            item: Box::new(item),
            description,
            flags: 3,
        });
        self
    }

    /// Adds an input. A dialog has at most 16 inputs.
    #[must_use]
    pub fn input(mut self, input: DialogInput) -> Self {
        self.inputs.push(input);
        self
    }

    /// Adds a button to a dialog of [`Dialog::new`]: a label, which answers, or
    /// a [`DialogButton`]. The answer counts the buttons from 0.
    #[must_use]
    pub fn button(mut self, button: impl Into<DialogButton>) -> Self {
        self.buttons.push(button.into());
        self
    }

    /// Adds a button that answers, with a tooltip.
    #[must_use]
    pub fn button_with_tooltip(self, label: Text, tooltip: Text) -> Self {
        self.button(DialogButton::new(label).tooltip(tooltip))
    }

    /// The button below the others, which Escape presses: of [`Dialog::new`],
    /// [`Dialog::list`] or [`Dialog::server_links`]. The answer counts it last.
    #[must_use]
    pub fn exit(mut self, button: impl Into<DialogButton>) -> Self {
        self.exit = Some(Box::new(button.into()));
        self
    }

    /// Whether Escape closes the dialog. It does unless this says no.
    #[must_use]
    pub const fn close_with_escape(mut self, escape: bool) -> Self {
        self.escape = escape;
        self
    }

    /// Whether the dialog pauses a single-player game. It does unless this says
    /// no. It does nothing to the instance.
    #[must_use]
    pub const fn pause(mut self, pause: bool) -> Self {
        self.pause = pause;
        self
    }

    /// What the client does after a button. [`AfterAction::None`] also ends the
    /// pause, as vanilla asks.
    #[must_use]
    pub const fn after_action(mut self, after: AfterAction) -> Self {
        self.after = after;
        if matches!(after, AfterAction::None) {
            self.pause = false;
        }
        self
    }
}
