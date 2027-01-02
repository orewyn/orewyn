//! The values of `look`: what entity an NPC appears as
//! ([ADR-0382](../../../../docs/adr/ADR-0382-npcs-of-any-entity-kind.md)). Each
//! key is checked against the kind and turned into its index in the entity data
//! of vanilla 26.4.

use orewyn_shared::nbt;
use orewyn_shared::world::tag::{Compound, Tag};

use crate::kernel::Worlds;
use crate::kernel::entities::sizes::living_size;
use crate::kernel::entity_tracking::EntityKind;
use crate::model::appearance::{POSES, Packed, villager};
use crate::model::{Metadata, NpcForm, Pose};
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_entities::describe;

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

/// The form that one call of `look` asks for.
pub(crate) fn form(worlds: &Worlds, kind: &str, data: &[u8]) -> Result<NpcForm, ContractError> {
    if data.len() > MAX_DATA {
        return Err(failed(format!("at most {MAX_DATA} bytes of NPC look")));
    }
    let (number_of_kind, kind) = kind_of(kind)?;
    let mut compound = nbt::read_unnamed(data).map_err(|_| failed("the look does not read"))?;
    let mut form = NpcForm {
        kind: number_of_kind,
        // A client refuses a painting that faces down, the default: it faces south.
        data: if kind == "painting" { SOUTH } else { 0 },
        ..NpcForm::default()
    };
    let mut packed = Packed::default();
    let villager = villager(kind, &mut compound).map_err(|key| refused(kind, key))?;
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
            ("carried_block", Tag::Int(state))
                if u32::try_from(*state).map_or(true, |s| worlds.state_name(s).is_err()) =>
            {
                return Err(refused(kind, &key));
            }
            _ => match packed.key(kind, &key, &tag) {
                Some(true) => {}
                Some(false) => return Err(refused(kind, &key)),
                None => {
                    rest.insert(key, tag);
                }
            },
        }
    }
    form.metadata.extend(packed.finish());
    form.metadata.extend(villager);
    if !rest.is_empty() {
        if number_of_kind.is_none() {
            let key = rest.keys().next().cloned().unwrap_or_default();
            return Err(failed(format!("a `player` has no `{key}`")));
        }
        let described = describe::metadata(worlds, kind, &nbt::write_unnamed(&rest))?;
        form.metadata.extend(described);
    }
    Ok(form)
}

/// The stack of an `item` entity, which is packed as that of an item display.
fn dropped(worlds: &Worlds, stack: Tag) -> Result<Metadata, ContractError> {
    let data = nbt::write_unnamed(&Compound::from([("item".to_owned(), stack)]));
    let value = describe::metadata(worlds, "item_display", &data)?.pop();
    let (_, value) = value.ok_or_else(|| refused("item", "item"))?;
    Ok((ITEM_STACK, value))
}
