//! The advancement screen on the wire.

use serde_json::Value;

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::model::{
    AdvancementCommand, AdvancementDisplay, AdvancementFrame, AdvancementNode, AdvancementScreen,
};
use crate::protocol::generated::play::clientbound::{SystemChat, UpdateAdvancements};
use crate::protocol::generated::types::{
    self as wire, AdvancementProgress, AdvancementType, ComponentPatch, CriterionProgress,
    ItemStackTemplate, PositionedAdvancement,
};
use crate::protocol::{
    Identifier, Nbt, NbtCompound, NbtList, Patch, PrefixedVec, TextComponent, VarInt, marker,
};

fn setup(e: &impl ToString) -> EdgeError {
    EdgeError::Setup(e.to_string())
}

fn nbt(value: &Value) -> Result<Nbt, EdgeError> {
    Ok(match value {
        Value::String(s) => Nbt::String(s.clone()),
        Value::Bool(b) => Nbt::Byte(i8::from(*b)),
        Value::Number(n) => n
            .as_i64()
            .and_then(|i| i32::try_from(i).ok())
            .map_or_else(|| Nbt::Double(n.as_f64().unwrap_or(0.0)), Nbt::Int),
        Value::Array(list) => {
            // An NBT list holds one type, so plain text among compounds becomes one.
            let mixed = list.iter().any(Value::is_object);
            let list = list.iter().map(|v| match v {
                Value::String(s) if mixed => nbt(&serde_json::json!({ "text": s })),
                v => nbt(v),
            });
            let list = list.collect::<Result<_, _>>()?;
            Nbt::List(NbtList::new(list).map_err(|e| setup(&e))?)
        }
        Value::Object(map) => {
            let mut compound = NbtCompound::default();
            for (key, value) in map {
                compound.insert(key.as_str(), nbt(value)?);
            }
            Nbt::Compound(compound)
        }
        Value::Null => return Err(setup(&"a null in a text component")),
    })
}

fn text(value: &Value) -> Result<TextComponent, EdgeError> {
    TextComponent::from_nbt(nbt(value)?).map_err(|e| setup(&e))
}

/// Whether a client can be sent `value` as a text component.
pub(crate) fn encodable_text(value: &Value) -> bool {
    text(value).is_ok()
}

fn id(text: &str) -> Result<Identifier, EdgeError> {
    Identifier::new(text).map_err(|e| setup(&e))
}

fn list<T, const N: usize>(items: Vec<T>) -> Result<PrefixedVec<T, N>, EdgeError> {
    PrefixedVec::new(items).map_err(|e| setup(&e))
}

fn display(d: &AdvancementDisplay) -> Result<wire::AdvancementDisplay, EdgeError> {
    Ok(wire::AdvancementDisplay {
        title: text(&d.title)?,
        description: text(&d.description)?,
        // ponytail: an icon goes without its components, so an ominous banner looks plain.
        // Upgrade path: encode the components of the template with `edge::components`.
        icon: ItemStackTemplate {
            item: VarInt(d.icon.0),
            count: VarInt(d.icon.1.into()),
            components: ComponentPatch {
                changes: Patch {
                    added: Vec::new(),
                    removed: Vec::new(),
                },
            },
        },
        frame: match d.frame {
            AdvancementFrame::Task => AdvancementType::Task,
            AdvancementFrame::Challenge => AdvancementType::Challenge,
            AdvancementFrame::Goal => AdvancementType::Goal,
        },
        background: d.background.as_deref().map(id).transpose()?,
        show_toast: d.show_toast,
        hidden: d.hidden,
    })
}

fn node(n: &AdvancementNode) -> Result<PositionedAdvancement, EdgeError> {
    let requirements = n
        .requirements
        .iter()
        .map(|group| {
            let names = group.iter().map(|c| name(c)).collect::<Result<_, _>>()?;
            list(names)
        })
        .collect::<Result<_, EdgeError>>()?;
    Ok(PositionedAdvancement {
        id: id(&n.id)?,
        advancement: wire::Advancement {
            parent: n.parent.as_deref().map(id).transpose()?,
            display: n.display.as_ref().map(display).transpose()?,
            requirements: list(requirements)?,
            sends_telemetry: false,
        },
        x: n.position.0,
        y: n.position.1,
    })
}

fn name(text: &str) -> Result<crate::protocol::BoundedString<32_767>, EdgeError> {
    crate::protocol::BoundedString::new(text.to_owned()).map_err(|e| setup(&e))
}

pub(crate) async fn run(
    io: &mut Io<marker::Play>,
    command: &AdvancementCommand,
) -> Result<(), EdgeError> {
    match command {
        AdvancementCommand::Screen(screen) => show(io, screen).await,
        AdvancementCommand::Announce(message) => announce(io, message).await,
    }
}

/// A system message from the JSON of a text component.
async fn announce(io: &mut Io<marker::Play>, message: &Value) -> Result<(), EdgeError> {
    io.send(&SystemChat {
        content: text(message)?,
        overlay: false,
    })
    .await?;
    Ok(())
}

/// Sends one change of the screen.
async fn show(io: &mut Io<marker::Play>, screen: &AdvancementScreen) -> Result<(), EdgeError> {
    let progress = screen
        .progress
        .iter()
        .map(|p| {
            let criteria = p.criteria.iter().map(|(criterion, at)| {
                Ok(CriterionProgress {
                    name: name(criterion)?,
                    obtained: *at,
                })
            });
            Ok(AdvancementProgress {
                id: id(&p.id)?,
                criteria: list(criteria.collect::<Result<_, EdgeError>>()?)?,
            })
        })
        .collect::<Result<_, EdgeError>>()?;
    let added = screen.added.iter().map(node).collect::<Result<_, _>>()?;
    let removed = screen
        .removed
        .iter()
        .map(|r| id(r))
        .collect::<Result<_, _>>()?;
    io.send(&UpdateAdvancements {
        reset: screen.reset,
        added: list(added)?,
        removed: list(removed)?,
        progress: list(progress)?,
        show: true,
    })
    .await?;
    Ok(())
}
