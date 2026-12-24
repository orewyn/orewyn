//! The client side of a dialog: what it shows, and pressing a button.

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::CustomClickAction;
use crate::protocol::{
    IdOr, Identifier, LengthPrefixed, Nbt, NbtCompound, OptionalNbt, TextComponent,
};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::markup::markup;
use crate::tools::testclient::world::Seen;

/// A dialog as the client holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownDialog {
    /// The title, as markup.
    pub title: String,
    /// The paragraphs, as markup.
    pub body: Vec<String>,
    /// The key and the vanilla type of each input, such as `minecraft:text`.
    pub inputs: Vec<(String, String)>,
    /// The label of each button, as markup.
    pub buttons: Vec<String>,
}

fn entries<'a>(dialog: &'a Nbt, name: &str) -> impl Iterator<Item = &'a NbtCompound> {
    let list = match dialog.as_compound().and_then(|d| d.get(name)) {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    };
    list.iter().filter_map(Nbt::as_compound)
}

fn text(nbt: Option<&Nbt>) -> String {
    nbt.and_then(|n| TextComponent::from_nbt(n.clone()).ok())
        .map(|t| markup(&t))
        .unwrap_or_default()
}

fn string(entry: &NbtCompound, name: &str) -> String {
    entry
        .get(name)
        .and_then(Nbt::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn shown(dialog: &Nbt) -> ShownDialog {
    ShownDialog {
        title: text(dialog.as_compound().and_then(|d| d.get("title"))),
        body: entries(dialog, "body")
            .map(|b| text(b.get("contents")))
            .collect(),
        inputs: entries(dialog, "inputs")
            .map(|i| (string(i, "key"), string(i, "type")))
            .collect(),
        buttons: entries(dialog, "actions")
            .map(|a| text(a.get("label")))
            .collect(),
    }
}

/// What a dialog packet shows. Keeps an inline dialog for the click.
pub(crate) fn seen(open: &mut Option<Nbt>, packet: &Clientbound) -> Option<Seen> {
    Some(match packet {
        Clientbound::ShowDialog(s) => match &s.dialog {
            IdOr::Inline(dialog) => {
                *open = Some(dialog.clone());
                Seen::Dialog(shown(dialog))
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
    /// The click that a vanilla client sends for a button (0 first) of the dialog
    /// it was shown, with `typed` in the inputs of those keys: a checkbox takes
    /// `true` or `false`. The other inputs keep their initial values.
    ///
    /// # Errors
    ///
    /// Fails when no inline dialog was shown or it has no such button.
    pub fn dialog_click(
        &self,
        button: usize,
        typed: &[(&str, &str)],
    ) -> Result<CustomClickAction, ClientError> {
        let missing = || ClientError::Unexpected("no dialog with that button".into());
        let dialog = self.dialog.as_ref().ok_or_else(missing)?;
        let action = entries(dialog, "actions")
            .nth(button)
            .and_then(|a| a.get("action"))
            .and_then(Nbt::as_compound)
            .ok_or_else(missing)?;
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

    /// Presses a button of the dialog, as [`Self::dialog_click`] describes it.
    ///
    /// # Errors
    ///
    /// As `dialog_click`, and on a closed connection.
    pub async fn click_dialog(
        &mut self,
        button: usize,
        typed: &[(&str, &str)],
    ) -> Result<(), ClientError> {
        let click = self.dialog_click(button, typed)?;
        self.send_packet(&click).await
    }
}
