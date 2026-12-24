//! Old data versions. The names of a chunk go to `orewyn:world-upgrade/api` as chunk NBT, as the
//! reference hands its data converter the palettes and block entities.

use crate::protocol::{Decode as _, Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::provider::UPGRADE_CHUNK;

use super::Polar;
use super::raw::{Names, RawChunk, RawEntity, text};

fn list(items: Vec<Nbt>) -> Result<Nbt, String> {
    NbtList::new(items).map(Nbt::List).map_err(text)
}

fn block_entry(state: &str) -> Nbt {
    let (name, properties) = state.split_once('[').unwrap_or((state, ""));
    let mut entry = NbtCompound::new().with("Name", Nbt::String(name.to_owned()));
    let mut map = NbtCompound::new();
    for (k, v) in properties
        .trim_end_matches(']')
        .split(',')
        .filter_map(|p| p.split_once('='))
    {
        map.insert(k, Nbt::String(v.to_owned()));
    }
    if map.iter().next().is_some() {
        entry.insert("Properties", Nbt::Compound(map));
    }
    Nbt::Compound(entry)
}

fn block_state(entry: &Nbt) -> Option<String> {
    let c = entry.as_compound()?;
    let name = c.get("Name")?.as_str()?;
    let properties = c.get("Properties").and_then(Nbt::as_compound);
    let properties: Vec<String> = properties
        .into_iter()
        .flat_map(NbtCompound::iter)
        .filter_map(|(k, v)| Some(format!("{k}={}", v.as_str()?)))
        .collect();
    if properties.is_empty() {
        Some(name.to_owned())
    } else {
        Some(format!("{name}[{}]", properties.join(",")))
    }
}

fn container(names: &Names, entry: impl Fn(&str) -> Nbt) -> Result<Nbt, String> {
    let palette = names.names.iter().map(|n| entry(n)).collect();
    Ok(Nbt::Compound(
        NbtCompound::new().with("palette", list(palette)?),
    ))
}

/// Replaces the names of `target` with those of `nbt`. The packed entries index the palette, so
/// its length must not change.
fn read_back(
    nbt: Option<&Nbt>,
    target: &mut Names,
    name: impl Fn(&Nbt) -> Option<String>,
) -> Result<(), String> {
    let palette = match nbt
        .and_then(Nbt::as_compound)
        .and_then(|c| c.get("palette"))
    {
        Some(Nbt::List(l)) => l.items(),
        _ => return Err("the upgrader dropped a palette".into()),
    };
    let names: Option<Vec<String>> = palette.iter().map(name).collect();
    let names = names.ok_or("the upgrader left a palette entry without a name")?;
    if names.len() != target.names.len() {
        return Err("the upgrader changed the length of a palette".into());
    }
    target.names = names;
    Ok(())
}

fn entity_nbt(e: &RawEntity) -> Nbt {
    let mut c = e.nbt.clone();
    if let Some(id) = &e.id {
        c.insert("id", Nbt::String(id.clone()));
    }
    c.insert("x", Nbt::Int(e.pos.x));
    c.insert("y", Nbt::Int(e.pos.y));
    c.insert("z", Nbt::Int(e.pos.z));
    Nbt::Compound(c)
}

fn input_nbt(data_version: i32, raw: &RawChunk) -> Result<Vec<u8>, String> {
    let mut sections = Vec::new();
    for (i, section) in raw.sections.iter().enumerate() {
        let Some(s) = section else { continue };
        let entry = NbtCompound::new()
            .with("Y", Nbt::Int(i32::try_from(i).map_err(text)?))
            .with("block_states", container(&s.blocks, block_entry)?)
            .with(
                "biomes",
                container(&s.biomes, |n| Nbt::String(n.to_owned()))?,
            );
        sections.push(Nbt::Compound(entry));
    }
    let chunk = NbtCompound::new()
        .with("DataVersion", Nbt::Int(data_version))
        .with("sections", list(sections)?)
        .with(
            "block_entities",
            list(raw.entities.iter().map(entity_nbt).collect())?,
        );
    Ok(encode_to_vec(&chunk))
}

pub(super) fn chunk(polar: &Polar, data_version: i32, raw: &mut RawChunk) -> Result<(), String> {
    let input = input_nbt(data_version, raw)?;
    let out = polar
        .upgrader
        .upgrade(UPGRADE_CHUNK, data_version, &input)?;
    // An upgrader with nothing to change gives the input back.
    if out == input {
        return Ok(());
    }
    let out = NbtCompound::decode(&mut out.as_slice()).map_err(text)?;
    let sections = match out.get("sections") {
        Some(Nbt::List(l)) => l.items(),
        _ => &[],
    };
    let mut sections = sections.iter().filter_map(Nbt::as_compound);
    for target in raw.sections.iter_mut().flatten() {
        let s = sections.next().ok_or("the upgrader dropped a section")?;
        read_back(s.get("block_states"), &mut target.blocks, block_state)?;
        read_back(s.get("biomes"), &mut target.biomes, |n| {
            n.as_str().map(str::to_owned)
        })?;
    }
    let entities = match out.get("block_entities") {
        Some(Nbt::List(l)) => l.items(),
        _ => &[],
    };
    if entities.len() != raw.entities.len() {
        return Err("the upgrader changed the number of block entities".into());
    }
    for (target, new) in raw.entities.iter_mut().zip(entities) {
        let new = new
            .as_compound()
            .ok_or("a block entity is not a compound")?;
        target.id = new.get("id").and_then(Nbt::as_str).map(str::to_owned);
        let mut nbt = NbtCompound::new();
        for (k, v) in new.iter() {
            if !["id", "x", "y", "z"].contains(&k) {
                nbt.insert(k, v.clone());
            }
        }
        target.nbt = nbt;
    }
    Ok(())
}
