//! A dialog that a plugin shows a player: one of vanilla's dialog screens
//! ([ADR-0342](../../../docs/adr/ADR-0342-plugin-dialogs.md),
//! [ADR-0388](../../../docs/adr/ADR-0388-every-kind-of-dialog.md)).

use serde::{Deserialize, Serialize};

use crate::model::item::ItemStack;
use crate::model::menu::MenuId;
use crate::model::text::Text;

mod action;

pub use action::{ButtonAction, DIALOG_COMMAND, DIALOG_COPY, DIALOG_URL, DialogButton, DialogKind};

/// The most body lines of a dialog.
pub const DIALOG_BODY: usize = 32;
/// The most inputs of a dialog.
pub const DIALOG_INPUTS: usize = 16;
/// The most buttons of a dialog.
pub const DIALOG_BUTTONS: usize = 32;
/// The most options of a single-option input.
pub const DIALOG_OPTIONS: usize = 32;
/// The longest key of an input and ID of an option, in bytes.
pub const DIALOG_KEY: usize = 32;
/// The most characters that a text input takes.
pub const DIALOG_TEXT: u16 = 1024;
/// The most lines of a text input with several lines.
pub const DIALOG_LINES: u8 = 64;
/// The tallest text input with several lines, in pixels.
pub const DIALOG_HEIGHT: u16 = 512;
/// The most dialogs that one dialog holds with itself, through its lists and buttons.
pub const DIALOG_NODES: usize = 32;
/// The deepest that dialogs nest.
pub const DIALOG_DEPTH: usize = 4;
/// The most bytes of a dialog as a plugin sends it.
pub const DIALOG_BYTES: usize = 256 * 1024;
/// The ID of the click that shows another dialog of the data packs; its payload is the
/// ID of that dialog.
pub const DIALOG_LINK: &str = "orewyn:pack-dialog";

/// A dialog as one player sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dialog {
    /// Which dialog of which plugin it is.
    pub id: MenuId,
    /// The title.
    pub title: Text,
    /// The label of a button that leads here; `None` shows the title.
    pub external_title: Option<Text>,
    /// What is above the inputs.
    pub body: Vec<DialogBody>,
    /// The fields that the player fills in.
    pub inputs: Vec<DialogInput>,
    /// Whether Escape closes it.
    pub escape: bool,
    /// Whether it pauses a single-player game.
    pub pause: bool,
    /// What the client does with the screen after a button.
    pub after: AfterAction,
    /// The type of the dialog, with its buttons.
    pub kind: DialogKind,
}

impl Dialog {
    /// The buttons that the dialog shows of its own, in the order that an answer
    /// counts them. The entries of a list are not among them.
    #[must_use]
    pub fn buttons(&self) -> Vec<&DialogButton> {
        self.kind.buttons()
    }

    /// The dialogs that this one leads to: the entries of a list, then those of
    /// its buttons.
    pub fn children(&self) -> impl Iterator<Item = &Self> {
        let listed = match &self.kind {
            DialogKind::List { dialogs, .. } => dialogs.as_slice(),
            _ => &[],
        };
        let shown = self.buttons().into_iter().filter_map(|b| match &b.action {
            ButtonAction::Show(dialog) => Some(&**dialog),
            _ => None,
        });
        listed.iter().chain(shown)
    }

    /// This dialog and all that it leads to, parents first.
    #[must_use]
    pub fn tree(&self) -> Vec<&Self> {
        let mut out = vec![self];
        out.extend(self.children().flat_map(Self::tree));
        out
    }
}

/// What the client does with the screen after a button.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AfterAction {
    /// Closes it.
    #[default]
    Close,
    /// Keeps it, so it answers again.
    None,
    /// Waits for the instance to show another dialog or close this one.
    Wait,
}

/// One part of the body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DialogBody {
    /// A paragraph.
    Message(Text),
    /// An item.
    Item {
        /// The item.
        stack: ItemStack,
        /// The text beside it.
        description: Option<Text>,
        /// Whether the client draws the count and the damage bar.
        decorations: bool,
        /// Whether pointing at it shows its tooltip.
        tooltip: bool,
    },
}

/// One field of a dialog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DialogInput {
    /// The name of its value in the answer: ASCII letters, digits and `_`.
    pub key: String,
    /// The label.
    pub label: Text,
    /// What it takes.
    pub kind: InputKind,
}

/// What a field takes. The numbers are finite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum InputKind {
    /// A line of text.
    Text {
        /// What it starts with.
        initial: String,
        /// The most characters, 1 to [`DIALOG_TEXT`].
        max_length: u16,
        /// Several lines; `None` is one line.
        multiline: Option<Multiline>,
    },
    /// A checkbox.
    Boolean {
        /// Whether it starts ticked.
        initial: bool,
    },
    /// One of several options.
    Choice {
        /// Each ID with what the button shows.
        options: Vec<(String, Text)>,
        /// The index that it starts on.
        initial: usize,
    },
    /// A slider.
    Number {
        /// The lowest value.
        start: f32,
        /// The highest value.
        end: f32,
        /// The distance between values; `None` leaves them free.
        step: Option<f32>,
        /// Where it starts.
        initial: f32,
    },
}

/// A text input with several lines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Multiline {
    /// The most lines, 1 to [`DIALOG_LINES`]; `None` does not limit them.
    pub max_lines: Option<u8>,
    /// The height of the box, 1 to [`DIALOG_HEIGHT`]; `None` is the client's.
    pub height: Option<u16>,
}

/// The value of one input in an answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DialogValue {
    /// Of a text input, or the option ID of a choice.
    Text(String),
    /// Of a checkbox.
    Flag(bool),
    /// Of a slider.
    Number(f32),
}

/// A player's answer to a dialog: the button they pressed and what the inputs held.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct DialogAnswer {
    /// Which dialog.
    pub dialog: MenuId,
    /// The button, 0 first.
    pub button: u8,
    /// The value of each input, by its key, in the order of the inputs.
    pub values: Vec<(String, DialogValue)>,
}

// Every number is finite: the host refuses others, and the edge drops them.
impl Eq for Dialog {}
impl Eq for DialogBody {}
impl Eq for DialogInput {}
impl Eq for InputKind {}
impl Eq for DialogValue {}
impl Eq for DialogAnswer {}
