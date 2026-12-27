//! A dialog as the NBT that vanilla reads.

use crate::model::{
    AfterAction, ButtonAction, Dialog, DialogBody, DialogButton, DialogInput, DialogKind,
    InputKind, Text,
};
use crate::protocol::{Nbt, NbtCompound, NbtList};

use crate::edge::error::EdgeError;
use crate::edge::states::dialog::{BUTTON, CLICK, NODE, SEQ};
use crate::edge::states::world::component;

fn text(t: &Text) -> Result<Nbt, EdgeError> {
    Ok(component(t)?.as_nbt().clone())
}

fn string(s: &str) -> Nbt {
    Nbt::String(s.to_owned())
}

fn flag(b: bool) -> Nbt {
    Nbt::Byte(b.into())
}

fn typed(kind: &str) -> NbtCompound {
    NbtCompound::new().with("type", string(&format!("minecraft:{kind}")))
}

fn list(items: Vec<NbtCompound>) -> Result<Nbt, EdgeError> {
    NbtList::new(items.into_iter().map(Nbt::Compound).collect())
        .map(Nbt::List)
        .map_err(|e| EdgeError::Setup(e.to_string()))
}

/// The dialog that the client is shown, with the ones that it leads to inline.
pub(super) struct Definition<'a> {
    /// The number of this showing.
    pub(super) seq: i32,
    /// All its dialogs, as [`Dialog::tree`] lists them; an answer names one.
    pub(super) tree: Vec<&'a Dialog>,
}

impl Definition<'_> {
    pub(super) fn dialog(&self, dialog: &Dialog) -> Result<Nbt, EdgeError> {
        let node = self.tree.iter().position(|d| std::ptr::eq(*d, dialog));
        let node = i32::try_from(node.unwrap_or_default()).unwrap_or(i32::MAX);
        let after = match dialog.after {
            AfterAction::Close => "close",
            AfterAction::None => "none",
            AfterAction::Wait => "wait_for_response",
        };
        let mut out = NbtCompound::new()
            .with("title", text(&dialog.title)?)
            .with("can_close_with_escape", flag(dialog.escape))
            .with("pause", flag(dialog.pause))
            .with("after_action", string(after));
        if let Some(title) = &dialog.external_title {
            out.insert("external_title", text(title)?);
        }
        if !dialog.body.is_empty() {
            let body = dialog.body.iter().map(body);
            out.insert("body", list(body.collect::<Result<_, _>>()?)?);
        }
        if !dialog.inputs.is_empty() {
            let inputs = dialog.inputs.iter().map(input);
            out.insert("inputs", list(inputs.collect::<Result<_, _>>()?)?);
        }
        self.kind(node, &dialog.kind, &mut out)?;
        Ok(Nbt::Compound(out))
    }

    /// The type and the buttons, counted as [`Dialog::buttons`] counts them.
    fn kind(&self, node: i32, kind: &DialogKind, out: &mut NbtCompound) -> Result<(), EdgeError> {
        let button = |n, b: &DialogButton| self.button(node, n, b).map(Nbt::Compound);
        let (name, exit) = match kind {
            DialogKind::MultiAction { actions, exit } => {
                let actions = (0..)
                    .zip(actions)
                    .map(|(n, b)| self.button(node, n, b))
                    .collect::<Result<_, _>>()?;
                out.insert("actions", list(actions)?);
                let n = i32::try_from(kind.buttons().len()).unwrap_or(i32::MAX) - 1;
                ("multi_action", exit.as_ref().map(|b| (n, b)))
            }
            DialogKind::Notice(b) => {
                out.insert("action", button(0, b)?);
                ("notice", None)
            }
            DialogKind::Confirmation { yes, no } => {
                out.insert("yes", button(0, yes)?);
                out.insert("no", button(1, no)?);
                ("confirmation", None)
            }
            DialogKind::List { dialogs, exit } => {
                let dialogs = dialogs.iter().map(|d| match self.dialog(d)? {
                    Nbt::Compound(c) => Ok(c),
                    _ => Err(EdgeError::Setup("a dialog is a compound".into())),
                });
                out.insert("dialogs", list(dialogs.collect::<Result<_, _>>()?)?);
                ("dialog_list", exit.as_ref().map(|b| (0, b)))
            }
            DialogKind::ServerLinks { exit } => ("server_links", exit.as_ref().map(|b| (0, b))),
        };
        out.insert("type", string(&format!("minecraft:{name}")));
        if let Some((n, b)) = exit {
            out.insert("exit_action", button(n, b)?);
        }
        Ok(())
    }

    fn button(&self, node: i32, n: i32, button: &DialogButton) -> Result<NbtCompound, EdgeError> {
        let mut out = NbtCompound::new().with("label", text(&button.label)?);
        if let Some(tooltip) = &button.tooltip {
            out.insert("tooltip", text(tooltip)?);
        }
        if let Some(action) = self.action(node, n, &button.action)? {
            out.insert("action", Nbt::Compound(action));
        }
        Ok(out)
    }

    fn action(
        &self,
        node: i32,
        n: i32,
        action: &ButtonAction,
    ) -> Result<Option<NbtCompound>, EdgeError> {
        Ok(Some(match action {
            ButtonAction::Answer => {
                let additions = NbtCompound::new()
                    .with(SEQ, Nbt::Int(self.seq))
                    .with(NODE, Nbt::Int(node))
                    .with(BUTTON, Nbt::Int(n));
                typed("dynamic/custom")
                    .with("id", string(CLICK))
                    .with("additions", Nbt::Compound(additions))
            }
            ButtonAction::Nothing => return Ok(None),
            ButtonAction::OpenUrl(url) => typed("open_url").with("url", string(url)),
            ButtonAction::Copy(value) => typed("copy_to_clipboard").with("value", string(value)),
            ButtonAction::Suggest(c) => typed("suggest_command").with("command", string(c)),
            // Vanilla refuses a template without a variable.
            ButtonAction::Run(c) if c.contains("$(") => {
                typed("dynamic/run_command").with("template", string(c))
            }
            ButtonAction::Run(c) => typed("run_command").with("command", string(c)),
            ButtonAction::Show(dialog) => typed("show_dialog").with("dialog", self.dialog(dialog)?),
        }))
    }
}

fn body(part: &DialogBody) -> Result<NbtCompound, EdgeError> {
    Ok(match part {
        DialogBody::Message(line) => typed("plain_message").with("contents", text(line)?),
        DialogBody::Item {
            stack,
            description,
            decorations,
            tooltip,
        } => {
            let mut out = typed("item")
                .with("item", Nbt::Compound(stack.to_nbt()))
                .with("show_decorations", flag(*decorations))
                .with("show_tooltip", flag(*tooltip));
            if let Some(description) = description {
                let contents = NbtCompound::new().with("contents", text(description)?);
                out.insert("description", Nbt::Compound(contents));
            }
            out
        }
    })
}

fn input(input: &DialogInput) -> Result<NbtCompound, EdgeError> {
    let out = |kind| -> Result<NbtCompound, EdgeError> {
        Ok(typed(kind)
            .with("key", string(&input.key))
            .with("label", text(&input.label)?))
    };
    Ok(match &input.kind {
        InputKind::Text {
            initial,
            max_length,
            multiline,
        } => {
            let mut out = out("text")?
                .with("initial", string(initial))
                .with("max_length", Nbt::Int((*max_length).into()));
            if let Some(multiline) = multiline {
                let mut lines = NbtCompound::new();
                if let Some(max) = multiline.max_lines {
                    lines.insert("max_lines", Nbt::Int(max.into()));
                }
                if let Some(height) = multiline.height {
                    lines.insert("height", Nbt::Int(height.into()));
                }
                out.insert("multiline", Nbt::Compound(lines));
            }
            out
        }
        InputKind::Boolean { initial } => out("boolean")?.with("initial", flag(*initial)),
        InputKind::Choice { options, initial } => {
            let options = options.iter().enumerate().map(|(n, (id, shown))| {
                Ok(NbtCompound::new()
                    .with("id", string(id))
                    .with("display", text(shown)?)
                    .with("initial", flag(n == *initial)))
            });
            let options = options.collect::<Result<_, EdgeError>>()?;
            out("single_option")?.with("options", list(options)?)
        }
        InputKind::Number {
            start,
            end,
            step,
            initial,
        } => {
            let mut out = out("number_range")?
                .with("start", Nbt::Float(*start))
                .with("end", Nbt::Float(*end))
                .with("initial", Nbt::Float(*initial));
            if let Some(step) = step {
                out.insert("step", Nbt::Float(*step));
            }
            out
        }
    })
}
