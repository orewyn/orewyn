//! The values of `look`: what entity an NPC appears as
//! ([ADR i0543](../../../../docs/adr/i0543-npcs-of-any-entity-kind.md)). Each
//! key is checked against the kind and turned into its index in the entity data
//! of vanilla 26.4.

use std::collections::BTreeMap;

use orewyn_shared::world::tag::{Compound, Tag, binary};

use crate::kernel::Worlds;
use crate::kernel::entities::sizes::living_size;
use crate::kernel::entity_tracking::EntityKind;
use crate::model::{Metadata, MetadataValue, NpcForm, Pose, VariantRegistry};
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_entities::describe;

mod names;
mod table;
use names::POSES;
use table::{Form, Out, row, villager};

/// The most bytes of one call: a long text and an item with its components.
const MAX_DATA: usize = 16_384;
/// The index of the stack of an `item` entity.
const ITEM_STACK: u8 = 8;
/// The number of the direction south.
const SOUTH: i32 = 3;
/// The range of vanilla's `scale` attribute.
const SCALE: std::ops::RangeInclusive<f32> = 0.0625..=16.0;

fn refused(kind: &str, key: &str) -> ContractError {
    failed(format!("`{key}` of a `{kind}` cannot be that"))
}

fn pose(name: &str) -> Option<Pose> {
    POSES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, pose)| pose)
}

/// The kind of `name`: its number, `None` for a player, and its name.
fn kind_of(name: &str) -> Result<(Option<u16>, &str), ContractError> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    if name == "player" {
        return Ok((None, name));
    }
    let kind = EntityKind::by_name(name);
    let kind = kind.ok_or_else(|| failed(format!("`{name}` is not an entity type")))?;
    Ok((Some(kind.0), name))
}

/// What the number or name of a key of a kind stands for.
fn number(form: &Form, tag: &Tag) -> Option<i32> {
    match (form, tag) {
        (Form::Flag(bit), Tag::Byte(v)) => Some(if *v == 0 { 0 } else { i32::from(*bit) }),
        (Form::Choice(names, shift), Tag::String(name)) => {
            let at = names.iter().position(|n| n == name)?;
            Some(i32::try_from(at).ok()? << shift)
        }
        (Form::Numbered(choices), Tag::String(name)) => {
            choices.iter().find(|(n, _)| n == name).map(|&(_, v)| v)
        }
        (Form::Int(low, high), Tag::Int(v)) if (low..=high).contains(&v) => Some(*v),
        _ => None,
    }
}

fn variant(registry: VariantRegistry, names: &[&str], tag: &Tag) -> Option<MetadataValue> {
    let Tag::String(name) = tag else { return None };
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    names
        .contains(&name)
        .then(|| MetadataValue::Variant(registry, name.into()))
}

/// The form that one call of `look` asks for.
pub(super) fn form(worlds: &Worlds, kind: &str, data: &[u8]) -> Result<NpcForm, ContractError> {
    if data.len() > MAX_DATA {
        return Err(failed(format!("at most {MAX_DATA} bytes of NPC look")));
    }
    let (number_of_kind, kind) = kind_of(kind)?;
    let mut compound = binary::read(data).map_err(|_| failed("the look does not read"))?;
    let mut form = NpcForm {
        kind: number_of_kind,
        // A client refuses a painting that faces down, the default: it faces south.
        data: if kind == "painting" { SOUTH } else { 0 },
        ..NpcForm::default()
    };
    // Keys that share one index add up: a sheep's colour and its shorn flag.
    let mut packed: BTreeMap<u8, (Out, i32)> = BTreeMap::new();
    let villager = villager(kind, &mut compound)?;
    let living = kind == "player" || living_size(kind).is_some();
    let mut rest = Compound::new();
    for (key, tag) in compound {
        match (key.as_str(), &tag) {
            ("scale", Tag::Float(scale)) if living && SCALE.contains(scale) => form.scale = *scale,
            ("pose", Tag::String(name)) => {
                form.pose = Some(pose(name).ok_or_else(|| refused(kind, &key))?);
            }
            // A display's own `scale` is one of the `describe` keys below.
            ("scale", _) if living => return Err(refused(kind, &key)),
            ("pose", _) => return Err(refused(kind, &key)),
            ("item", _) if kind == "item" => form.metadata.push(dropped(worlds, tag)?),
            ("block_state", Tag::Int(state)) if kind == "falling_block" => {
                let known = u32::try_from(*state).ok();
                known
                    .and_then(|s| worlds.state_name(s).ok())
                    .ok_or_else(|| refused(kind, &key))?;
                form.data = *state;
            }
            _ => match row(kind, &key) {
                Some(row) => {
                    if let Form::Variant(registry, names) = row.form {
                        let value = variant(registry, names, &tag);
                        let value = value.ok_or_else(|| refused(kind, &key))?;
                        form.metadata.push((row.index, value));
                        continue;
                    }
                    let value = number(&row.form, &tag).ok_or_else(|| refused(kind, &key))?;
                    let entry = packed.entry(row.index).or_insert((row.out, 0));
                    entry.1 |= value;
                }
                None => {
                    rest.insert(key, tag);
                }
            },
        }
    }
    form.metadata.extend(packed.into_iter().map(packed_value));
    form.metadata.extend(villager);
    if !rest.is_empty() {
        if number_of_kind.is_none() {
            let key = rest.keys().next().cloned().unwrap_or_default();
            return Err(failed(format!("a `player` has no `{key}`")));
        }
        let described = describe::metadata(worlds, kind, &binary::write(&rest))?;
        form.metadata.extend(described);
    }
    Ok(form)
}

/// The stack of an `item` entity, which is packed as that of an item display.
fn dropped(worlds: &Worlds, stack: Tag) -> Result<Metadata, ContractError> {
    let data = binary::write(&Compound::from([("item".to_owned(), stack)]));
    let value = describe::metadata(worlds, "item_display", &data)?.pop();
    let (_, value) = value.ok_or_else(|| refused("item", "item"))?;
    Ok((ITEM_STACK, value))
}

fn packed_value((index, (out, value)): (u8, (Out, i32))) -> Metadata {
    let value = match out {
        // A set of 8 flags: the lowest byte.
        Out::Byte => MetadataValue::Byte(i8::from_le_bytes([value.to_le_bytes()[0]])),
        Out::Int => MetadataValue::Int(value),
        Out::Bool => MetadataValue::Bool(value != 0),
    };
    (index, value)
}

#[cfg(test)]
mod tests;
