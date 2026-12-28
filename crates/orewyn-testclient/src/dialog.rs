//! The client side of a dialog: what it shows, and pressing a button.

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::CustomClickAction;
use crate::protocol::{IdOr, Identifier, LengthPrefixed, Nbt, NbtCompound, OptionalNbt};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::seen::Seen;

mod describe;

/// A dialog as the client holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShownDialog {
    /// The vanilla type, such as `multi_action`.
    pub kind: String,
    /// The title, as markup.
    pub title: String,
    /// The label of a button that leads here, if it is not the title.
    pub external_title: String,
    /// The settings that are not vanilla's defaults: `no-escape`, `no-pause`
    /// and `after=` with the action.
    pub settings: String,
    /// The paragraphs, as markup; an item is its ID, count and description.
    pub body: Vec<String>,
    /// The key and the vanilla type of each input, such as `minecraft:text`.
    pub inputs: Vec<(String, String)>,
    /// The label of each button, as markup, in the order that an answer counts
    /// them.
    pub buttons: Vec<String>,
    /// What each button does: `answer`, `nothing` or the vanilla action with
    /// its value.
    pub actions: Vec<String>,
    /// The entries of a list, then what the buttons show.
    pub dialogs: Vec<ShownDialog>,
}

fn entries<'a>(dialog: &'a Nbt, name: &str) -> impl Iterator<Item = &'a NbtCompound> {
    let list = match dialog.as_compound().and_then(|d| d.get(name)) {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    };
    list.iter().filter_map(Nbt::as_compound)
}

fn string(entry: &NbtCompound, name: &str) -> String {
    entry
        .get(name)
        .and_then(Nbt::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The buttons, in the order that an answer counts them.
fn buttons(dialog: &Nbt) -> Vec<&NbtCompound> {
    let one = |name| {
        let found = dialog.as_compound().and_then(|d| d.get(name));
        found.and_then(Nbt::as_compound)
    };
    entries(dialog, "actions")
        .chain(
            ["action", "yes", "no", "exit_action"]
                .into_iter()
                .filter_map(one),
        )
        .collect()
}

/// What a `show_dialog` button shows.
fn target(button: &NbtCompound) -> Option<&Nbt> {
    let action = button.get("action")?.as_compound()?;
    action.get("dialog")
}

/// What a dialog packet shows. Keeps an inline dialog for the click.
pub(crate) fn seen(open: &mut Option<Nbt>, packet: &Clientbound) -> Option<Seen> {
    Some(match packet {
        Clientbound::ShowDialog(s) => match &s.dialog {
            IdOr::Inline(dialog) => {
                *open = Some(dialog.clone());
                Seen::Dialog(describe::shown(dialog))
            }
            IdOr::Id(id) => {
                *open = None;
                Seen::RegistryDialog(*id)
            }
        },
        Clientbound::ClearDialog(_) => {
            *open = None;
            Seen::DialogCleared
        }
        _ => return None,
    })
}

/// What an input holds when the player types `typed`, or leaves it as it is.
fn value(input: &NbtCompound, typed: Option<&str>) -> Nbt {
    match string(input, "type").as_str() {
        "minecraft:boolean" => Nbt::Byte(
            typed
                .map_or_else(
                    || matches!(input.get("initial"), Some(Nbt::Byte(1))),
                    |t| t == "true",
                )
                .into(),
        ),
        "minecraft:number_range" => {
            match (typed.and_then(|t| t.parse().ok()), input.get("initial")) {
                (Some(n), _) => Nbt::Float(n),
                (None, initial) => initial.cloned().unwrap_or(Nbt::Float(0.0)),
            }
        }
        "minecraft:single_option" => {
            let options = Nbt::Compound(input.clone());
            let initial = entries(&options, "options")
                .find(|o| matches!(o.get("initial"), Some(Nbt::Byte(1))))
                .map(|o| string(o, "id"));
            Nbt::String(typed.map(str::to_owned).or(initial).unwrap_or_default())
        }
        _ => Nbt::String(typed.map_or_else(|| string(input, "initial"), str::to_owned)),
    }
}

impl TestClient {
    fn button(&self, button: usize) -> Result<&NbtCompound, ClientError> {
        let dialog = self.dialog.as_ref().ok_or_else(missing)?;
        buttons(dialog).get(button).copied().ok_or_else(missing)
    }

    /// The click that a vanilla client sends for a button (0 first) of the dialog
    /// it was shown, with `typed` in the inputs of those keys: a checkbox takes
    /// `true` or `false`. The other inputs keep their initial values.
    ///
    /// # Errors
    ///
    /// Fails when no inline dialog was shown, it has no such button or the
    /// button answers nothing.
    pub fn dialog_click(
        &self,
        button: usize,
        typed: &[(&str, &str)],
    ) -> Result<CustomClickAction, ClientError> {
        let dialog = self.dialog.as_ref().ok_or_else(missing)?;
        let action = self.button(button)?.get("action");
        let action = action.and_then(Nbt::as_compound).ok_or_else(missing)?;
        // A static `custom` action sends what it holds, without the inputs.
        if string(action, "type") == "minecraft:custom" {
            return Ok(CustomClickAction {
                id: Identifier::new(&string(action, "id")).map_err(|_| missing())?,
                payload: LengthPrefixed(OptionalNbt(action.get("payload").cloned())),
            });
        }
        let mut payload = action
            .get("additions")
            .and_then(Nbt::as_compound)
            .cloned()
            .unwrap_or_default();
        for input in entries(dialog, "inputs") {
            let key = string(input, "key");
            let typed = typed.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
            payload.insert(key, value(input, typed));
        }
        Ok(CustomClickAction {
            id: Identifier::new(&string(action, "id")).map_err(|_| missing())?,
            payload: LengthPrefixed(OptionalNbt(Some(Nbt::Compound(payload)))),
        })
    }

    /// Presses a button of the dialog, as [`Self::dialog_click`] describes it. A
    /// button that shows another dialog opens it here, as the client does.
    ///
    /// # Errors
    ///
    /// As `dialog_click`, and on a closed connection.
    pub async fn click_dialog(
        &mut self,
        button: usize,
        typed: &[(&str, &str)],
    ) -> Result<(), ClientError> {
        if let Some(next) = target(self.button(button)?) {
            self.dialog = Some(next.clone());
            return Ok(());
        }
        let click = self.dialog_click(button, typed)?;
        self.send_packet(&click).await
    }

    /// Opens an entry (0 first) of a dialog list, which sends nothing.
    ///
    /// # Errors
    ///
    /// Fails when the dialog that is shown has no such entry.
    pub fn open_listed_dialog(&mut self, entry: usize) -> Result<(), ClientError> {
        let dialog = self.dialog.as_ref().ok_or_else(missing)?;
        let next = entries(dialog, "dialogs").nth(entry).ok_or_else(missing)?;
        self.dialog = Some(Nbt::Compound(next.clone()));
        Ok(())
    }
}

fn missing() -> ClientError {
    ClientError::Unexpected("no dialog with that button".into())
}
